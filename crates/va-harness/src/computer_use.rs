//! Cross-platform Computer Use action protocol and fail-closed safety core.
//!
//! This module implements Parts 1, 4, and 6 of
//! `DEEP_RESEARCH_COMPUTER_USE.md` as pure, dependency-free Rust:
//!
//! * an ordered action protocol ([`ComputerAction`]) with coordinates in
//!   screenshot space, treated as **untrusted model output** and validated
//!   fail-closed by [`to_physical`];
//! * a fail-closed [`SafetyPolicy`] gate: per-app approval modes (default
//!   [`AppApprovalMode::AskEveryTime`]), app/domain allowlists that deny
//!   unknown targets by default, a hard takeover block for credential and
//!   payment fields, bounded step/time/cost budgets, and a shared kill-switch;
//! * a [`DesktopDriver`] trait with a deterministic [`DryRunDriver`] that
//!   records actions without ever touching the OS, mandatory post-action
//!   screenshot verification, and an append-only JSONL audit log.
//!
//! **Dry-run only.** No live OS input injection (`SendInput` or any
//! equivalent) exists in this module or anywhere in v2.7.0; a live Win32
//! capture/input driver is planned for v2.8.0.
//!
//! **Prompt-injection boundary:** screen text, OCR payloads, and any other
//! content observed through a driver can never mutate the safety policy or
//! widen an allowlist. This is enforced structurally: execution takes
//! `&SafetyPolicy` (read-only) everywhere, and no API in this module accepts
//! observed screen content as policy input.

use std::collections::BTreeMap;
use std::fmt;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::session::fnv1a64;

/// A rectangle in screenshot space. All fields are `f64` so scale math stays
/// in one numeric domain; origins may be non-zero for offset monitors.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ScreenRect {
    /// Left edge in screenshot pixels.
    pub x: f64,
    /// Top edge in screenshot pixels.
    pub y: f64,
    /// Width in screenshot pixels (must be finite and `> 0`).
    pub width: f64,
    /// Height in screenshot pixels (must be finite and `> 0`).
    pub height: f64,
}

/// Per-axis scale from screenshot pixels to physical screen pixels.
///
/// A downscaled screenshot of a 1920-wide display at 960 pixels has a uniform
/// scale of `2.0`: physical coordinates are larger than screenshot ones.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ScreenshotScale {
    /// Horizontal scale factor (must be finite and `> 0`).
    pub scale_x: f64,
    /// Vertical scale factor (must be finite and `> 0`).
    pub scale_y: f64,
}

impl ScreenshotScale {
    /// A uniform scale applied to both axes.
    pub fn uniform(scale: f64) -> Self {
        Self {
            scale_x: scale,
            scale_y: scale,
        }
    }
}

/// A point in screenshot space, as emitted by a model. Untrusted.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ScreenPoint {
    /// Horizontal coordinate in screenshot pixels.
    pub x: f64,
    /// Vertical coordinate in screenshot pixels.
    pub y: f64,
}

/// A validated point in physical screen pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhysicalPoint {
    /// Horizontal physical pixel.
    pub x: i32,
    /// Vertical physical pixel.
    pub y: i32,
}

/// Convert an untrusted screenshot-space point to physical pixels.
///
/// Formula (exact, pinned by tests):
/// `physical = round((point - bounds.origin) * scale)` per axis.
///
/// Validation is fail-closed and happens in screenshot space **before**
/// scaling: every value must be finite, the scale must be finite and `> 0`,
/// the bounds must have finite, positive size, and the point must lie inside
/// the half-open bounds `[origin, origin + size)` on both axes — so negative
/// coordinates (with a zero origin) and points on or beyond the far edge are
/// rejected as [`ComputerUseError::OutOfBounds`].
pub fn to_physical(
    point: ScreenPoint,
    scale: &ScreenshotScale,
    bounds: &ScreenRect,
) -> Result<PhysicalPoint, ComputerUseError> {
    if !point.x.is_finite() || !point.y.is_finite() {
        return Err(ComputerUseError::NonFinite);
    }
    if !scale.scale_x.is_finite() || !scale.scale_y.is_finite() {
        return Err(ComputerUseError::NonFinite);
    }
    if scale.scale_x <= 0.0 || scale.scale_y <= 0.0 {
        return Err(ComputerUseError::InvalidScale);
    }
    if !bounds.x.is_finite()
        || !bounds.y.is_finite()
        || !bounds.width.is_finite()
        || !bounds.height.is_finite()
    {
        return Err(ComputerUseError::NonFinite);
    }
    if bounds.width <= 0.0 || bounds.height <= 0.0 {
        return Err(ComputerUseError::InvalidBounds);
    }
    if point.x < bounds.x
        || point.y < bounds.y
        || point.x >= bounds.x + bounds.width
        || point.y >= bounds.y + bounds.height
    {
        return Err(ComputerUseError::OutOfBounds);
    }
    let px = ((point.x - bounds.x) * scale.scale_x).round();
    let py = ((point.y - bounds.y) * scale.scale_y).round();
    if !px.is_finite()
        || !py.is_finite()
        || px.abs() > i32::MAX as f64
        || py.abs() > i32::MAX as f64
    {
        return Err(ComputerUseError::OutOfBounds);
    }
    Ok(PhysicalPoint {
        x: px as i32,
        y: py as i32,
    })
}

impl ScreenPoint {
    /// Method wrapper around [`to_physical`].
    pub fn to_physical(
        self,
        scale: &ScreenshotScale,
        bounds: &ScreenRect,
    ) -> Result<PhysicalPoint, ComputerUseError> {
        to_physical(self, scale, bounds)
    }
}

/// Errors of the Computer Use protocol and safety core. All validation and
/// policy failures are explicit; nothing fails open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComputerUseError {
    /// A coordinate fell outside the validated screen bounds.
    OutOfBounds,
    /// A coordinate, scale, or bound was NaN or infinite.
    NonFinite,
    /// A scale factor was zero or negative.
    InvalidScale,
    /// Screen bounds had zero or negative size.
    InvalidBounds,
    /// The safety policy denied the batch before execution.
    PolicyDenied(String),
    /// A mutating batch required approval that was not granted.
    ApprovalRequired,
    /// A sensitive target requires human takeover.
    TakeoverRequired,
    /// The shared kill-switch aborted the batch.
    Aborted,
    /// The batch exceeded the configured step budget.
    StepLimitExceeded,
    /// The batch exceeded the configured duration budget.
    DurationLimitExceeded,
    /// The batch exceeded the configured cost budget.
    CostLimitExceeded,
    /// The desktop driver failed an action or a capture.
    DriverFailed(String),
    /// An action was structurally invalid (empty keys, empty text, ...).
    InvalidAction(String),
}

impl fmt::Display for ComputerUseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfBounds => write!(f, "coordinate out of bounds"),
            Self::NonFinite => write!(f, "non-finite coordinate, scale, or bounds"),
            Self::InvalidScale => write!(f, "scale factor must be finite and positive"),
            Self::InvalidBounds => write!(f, "screen bounds must have positive size"),
            Self::PolicyDenied(reason) => write!(f, "denied by safety policy: {reason}"),
            Self::ApprovalRequired => write!(f, "mutating actions require explicit approval"),
            Self::TakeoverRequired => write!(f, "sensitive target requires human takeover"),
            Self::Aborted => write!(f, "aborted by kill-switch"),
            Self::StepLimitExceeded => write!(f, "step limit exceeded"),
            Self::DurationLimitExceeded => write!(f, "duration limit exceeded"),
            Self::CostLimitExceeded => write!(f, "cost limit exceeded"),
            Self::DriverFailed(msg) => write!(f, "desktop driver failed: {msg}"),
            Self::InvalidAction(msg) => write!(f, "invalid action: {msg}"),
        }
    }
}

impl std::error::Error for ComputerUseError {}

/// Mouse buttons for click-family actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MouseButton {
    /// Primary button.
    Left,
    /// Secondary button.
    Right,
    /// Wheel / middle button.
    Middle,
}

/// One action in an ordered Computer Use batch.
///
/// JSON shape: serde externally tagged by `type` in snake_case, e.g.
/// `{"type":"click","button":"left","x":10.0,"y":20.0}`,
/// `{"type":"wait","ms":250}`, `{"type":"takeover","reason":"..."}`.
/// Coordinates are screenshot-space `f64` and always untrusted until they
/// pass [`to_physical`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ComputerAction {
    /// Capture a screenshot for verification.
    Screenshot,
    /// Move the pointer (no state change on the target).
    Move {
        /// Target x in screenshot pixels.
        x: f64,
        /// Target y in screenshot pixels.
        y: f64,
    },
    /// Click a mouse button at a point.
    Click {
        /// Which button.
        button: MouseButton,
        /// Target x in screenshot pixels.
        x: f64,
        /// Target y in screenshot pixels.
        y: f64,
    },
    /// Double-click a mouse button at a point.
    DoubleClick {
        /// Which button.
        button: MouseButton,
        /// Target x in screenshot pixels.
        x: f64,
        /// Target y in screenshot pixels.
        y: f64,
    },
    /// Drag from one point to another.
    Drag {
        /// Start x in screenshot pixels.
        from_x: f64,
        /// Start y in screenshot pixels.
        from_y: f64,
        /// End x in screenshot pixels.
        to_x: f64,
        /// End y in screenshot pixels.
        to_y: f64,
    },
    /// Scroll at a point by the given deltas (deltas may be negative, but
    /// must be finite).
    Scroll {
        /// Anchor x in screenshot pixels.
        x: f64,
        /// Anchor y in screenshot pixels.
        y: f64,
        /// Horizontal scroll delta.
        dx: f64,
        /// Vertical scroll delta.
        dy: f64,
    },
    /// Press a combination of keys, e.g. `["ctrl", "s"]`.
    Keypress {
        /// Key names, in order. Must be non-empty.
        keys: Vec<String>,
    },
    /// Type literal text.
    Type {
        /// Text to type. Must be non-empty.
        text: String,
    },
    /// Wait for the given number of milliseconds (virtual in dry-run).
    Wait {
        /// Milliseconds to wait.
        ms: u64,
    },
    /// Hand control to the human (credentials, payment, anything sensitive).
    Takeover {
        /// Why control is being handed over.
        reason: String,
    },
}

/// Whether an action can change state on the target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionTier {
    /// Observes or waits only; may auto-run under policy.
    ReadOnly,
    /// Changes state; gated by the per-app approval mode.
    Mutating,
}

impl ComputerAction {
    /// Deterministic tier classification.
    ///
    /// Read-only: `Screenshot`, `Move`, `Wait`. Mutating: `Click`,
    /// `DoubleClick`, `Drag`, `Scroll`, `Keypress`, `Type` — and `Takeover`:
    /// a takeover is not itself an OS mutation, but it changes session state
    /// (control passes to the human), so it is classified Mutating and is
    /// never auto-run as a read-only action. See also
    /// [`ComputerAction::is_takeover`].
    pub fn tier(&self) -> ActionTier {
        match self {
            Self::Screenshot | Self::Move { .. } | Self::Wait { .. } => ActionTier::ReadOnly,
            Self::Click { .. }
            | Self::DoubleClick { .. }
            | Self::Drag { .. }
            | Self::Scroll { .. }
            | Self::Keypress { .. }
            | Self::Type { .. }
            | Self::Takeover { .. } => ActionTier::Mutating,
        }
    }

    /// True only for the `Takeover` action.
    pub fn is_takeover(&self) -> bool {
        matches!(self, Self::Takeover { .. })
    }

    /// The primary screenshot-space point of the action, if it has one
    /// (the `from` point for `Drag`).
    pub fn primary_point(&self) -> Option<ScreenPoint> {
        match *self {
            Self::Move { x, y }
            | Self::Click { x, y, .. }
            | Self::DoubleClick { x, y, .. }
            | Self::Scroll { x, y, .. } => Some(ScreenPoint { x, y }),
            Self::Drag { from_x, from_y, .. } => Some(ScreenPoint {
                x: from_x,
                y: from_y,
            }),
            _ => None,
        }
    }

    /// Validate this action's structure and every coordinate it carries,
    /// fail-closed, against `scale`/`bounds`. Returns the physical primary
    /// point when the action has one.
    pub fn validate(
        &self,
        scale: &ScreenshotScale,
        bounds: &ScreenRect,
    ) -> Result<Option<PhysicalPoint>, ComputerUseError> {
        match self {
            Self::Drag {
                from_x,
                from_y,
                to_x,
                to_y,
            } => {
                let from = to_physical(
                    ScreenPoint {
                        x: *from_x,
                        y: *from_y,
                    },
                    scale,
                    bounds,
                )?;
                to_physical(ScreenPoint { x: *to_x, y: *to_y }, scale, bounds)?;
                Ok(Some(from))
            }
            Self::Scroll { x, y, dx, dy } => {
                if !dx.is_finite() || !dy.is_finite() {
                    return Err(ComputerUseError::NonFinite);
                }
                Ok(Some(to_physical(
                    ScreenPoint { x: *x, y: *y },
                    scale,
                    bounds,
                )?))
            }
            Self::Keypress { keys } => {
                if keys.is_empty() || keys.iter().any(|k| k.trim().is_empty()) {
                    return Err(ComputerUseError::InvalidAction(
                        "keypress requires at least one non-empty key".to_string(),
                    ));
                }
                Ok(None)
            }
            Self::Type { text } => {
                if text.is_empty() {
                    return Err(ComputerUseError::InvalidAction(
                        "type requires non-empty text".to_string(),
                    ));
                }
                Ok(None)
            }
            _ => match self.primary_point() {
                Some(point) => Ok(Some(to_physical(point, scale, bounds)?)),
                None => Ok(None),
            },
        }
    }
}

/// What the agent believes it is acting on. Supplied by the operator/plan,
/// never derived from screen content alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TargetContext {
    /// Application name, matched case-insensitively against policy lists.
    pub app_name: String,
    /// Active window title.
    pub window_title: String,
    /// Domain of the target when it is a web surface, if known.
    pub domain: Option<String>,
    /// Hint about the focused field (e.g. an accessibility label), if known.
    pub field_hint: Option<String>,
    /// True when the focused field is a password or payment field.
    pub is_password_or_payment: bool,
}

impl Default for TargetContext {
    fn default() -> Self {
        Self {
            app_name: "unknown".to_string(),
            window_title: String::new(),
            domain: None,
            field_hint: None,
            is_password_or_payment: false,
        }
    }
}

/// Lowercase markers that mark a target as credential/payment sensitive.
pub const SENSITIVE_MARKERS: &[&str] = &[
    "password",
    "passwd",
    "pin",
    "credit card",
    "card number",
    "cvv",
    "payment",
    "checkout",
    "bank",
    "secret",
    "otp",
    "two-factor",
    "2fa",
];

/// True when the target is credential/payment sensitive: the explicit flag
/// is set, or the window title / field hint contains a sensitive marker
/// (case-insensitive). Sensitive targets always require human takeover —
/// they are never auto-run and never screenshotted during takeover.
pub fn is_sensitive_target(target: &TargetContext) -> bool {
    if target.is_password_or_payment {
        return true;
    }
    let title = target.window_title.to_ascii_lowercase();
    let hint = target
        .field_hint
        .as_deref()
        .unwrap_or("")
        .to_ascii_lowercase();
    SENSITIVE_MARKERS
        .iter()
        .any(|marker| title.contains(marker) || hint.contains(marker))
}

/// Per-application approval mode (after Qoder's Computer Use precedent).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AppApprovalMode {
    /// Ask a human before any mutating batch fires. The strict default.
    #[default]
    AskEveryTime,
    /// Mutating actions may run without asking (read-only always may).
    AutoRun,
    /// No actions at all for this app.
    Disabled,
}

impl AppApprovalMode {
    /// Stable snake_case name (`ask_every_time` / `auto_run` / `disabled`).
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::AskEveryTime => "ask_every_time",
            Self::AutoRun => "auto_run",
            Self::Disabled => "disabled",
        }
    }
}

/// The verdict of a policy evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PolicyDecision {
    /// The action/batch may run.
    Allowed,
    /// A human must approve before it runs.
    NeedsApproval,
    /// A human must take over; the agent must not act or screenshot.
    RequireTakeover,
    /// The action/batch is forbidden under this policy.
    Denied,
}

impl PolicyDecision {
    /// Stable snake_case name used by the CLI and MCP surfaces:
    /// `allowed` / `needs_approval` / `takeover_required` / `denied`.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Allowed => "allowed",
            Self::NeedsApproval => "needs_approval",
            Self::RequireTakeover => "takeover_required",
            Self::Denied => "denied",
        }
    }
}

/// Fail-closed Computer Use safety policy.
///
/// Unknown apps and unknown domains are denied by default; mutating actions
/// gate on approval unless the app's mode is [`AppApprovalMode::AutoRun`];
/// sensitive targets always require takeover. Budgets bound every batch.
///
/// Screen/OCR content can never mutate a policy: runners take
/// `&SafetyPolicy`, never `&mut SafetyPolicy`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SafetyPolicy {
    /// Per-app approval modes, keyed by app name (matched case-insensitively).
    pub app_modes: BTreeMap<String, AppApprovalMode>,
    /// Mode for apps with no explicit entry. Defaults to `AskEveryTime`.
    pub default_mode: AppApprovalMode,
    /// Apps the agent may act on at all. Empty means **no** app is allowed.
    pub allowed_apps: Vec<String>,
    /// Domains the agent may act on. A target naming a domain that is not
    /// listed here is denied; a target with no domain is unaffected.
    pub allowed_domains: Vec<String>,
    /// Maximum actions in one batch.
    pub max_steps: usize,
    /// Maximum virtual+real duration of one batch, in milliseconds.
    pub max_duration_ms: u64,
    /// Maximum total cost of one batch, in micro-units. Only enforced when
    /// `cost_per_action_micros > 0`.
    pub max_cost_micros: u64,
    /// Flat simulated cost charged per executed action. `0` in dry-run by
    /// default, which disables cost enforcement (see `max_cost_micros`).
    pub cost_per_action_micros: u64,
}

impl Default for SafetyPolicy {
    fn default() -> Self {
        Self {
            app_modes: BTreeMap::new(),
            default_mode: AppApprovalMode::AskEveryTime,
            allowed_apps: Vec::new(),
            allowed_domains: Vec::new(),
            max_steps: 50,
            max_duration_ms: 60_000,
            max_cost_micros: 1_000_000,
            cost_per_action_micros: 0,
        }
    }
}

/// Aggregate verdict for a whole batch, computed before any action fires.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreflightReport {
    /// The batch-level decision.
    pub decision: PolicyDecision,
    /// Human-readable reasons for the decision (empty when plainly allowed).
    pub reasons: Vec<String>,
    /// Number of mutating actions in the batch.
    pub mutating_count: usize,
    /// Number of read-only actions in the batch.
    pub readonly_count: usize,
}

impl SafetyPolicy {
    /// The approval mode for an app: its explicit entry (case-insensitive)
    /// or the policy default.
    pub fn mode_for(&self, app: &str) -> AppApprovalMode {
        self.app_modes
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(app))
            .map(|(_, mode)| *mode)
            .unwrap_or(self.default_mode)
    }

    /// True only when the app is explicitly allowlisted (case-insensitive).
    pub fn app_allowed(&self, app: &str) -> bool {
        self.allowed_apps
            .iter()
            .any(|name| name.eq_ignore_ascii_case(app))
    }

    /// True when a domain may be acted on. `None` (no domain in scope) is
    /// allowed; a named domain must be allowlisted (case-insensitive), so
    /// unknown domains are denied by default.
    pub fn domain_allowed(&self, domain: Option<&str>) -> bool {
        match domain {
            None => true,
            Some(domain) => self
                .allowed_domains
                .iter()
                .any(|name| name.eq_ignore_ascii_case(domain)),
        }
    }

    /// Evaluate a single action against this policy for a target.
    ///
    /// Order is fail-closed and deliberate: sensitive targets require
    /// takeover for **any** action (including screenshots) before any
    /// allowlist or mode is consulted; then `Disabled`, unknown app, and
    /// unknown domain deny; read-only actions are allowed; mutating actions
    /// follow the app's approval mode.
    pub fn evaluate(&self, action: &ComputerAction, target: &TargetContext) -> PolicyDecision {
        if is_sensitive_target(target) {
            return PolicyDecision::RequireTakeover;
        }
        let mode = self.mode_for(&target.app_name);
        if mode == AppApprovalMode::Disabled {
            return PolicyDecision::Denied;
        }
        if !self.app_allowed(&target.app_name) {
            return PolicyDecision::Denied;
        }
        if !self.domain_allowed(target.domain.as_deref()) {
            return PolicyDecision::Denied;
        }
        match action.tier() {
            ActionTier::ReadOnly => PolicyDecision::Allowed,
            ActionTier::Mutating => match mode {
                AppApprovalMode::AutoRun => PolicyDecision::Allowed,
                AppApprovalMode::AskEveryTime => PolicyDecision::NeedsApproval,
                AppApprovalMode::Disabled => PolicyDecision::Denied,
            },
        }
    }

    /// Pre-flight an entire batch **before** any step executes.
    ///
    /// Priority: takeover (sensitive target) over denied over
    /// needs-approval over allowed. A batch longer than `max_steps` is
    /// denied. Reasons are collected for every distinct gate that fired.
    pub fn preflight(&self, actions: &[ComputerAction], target: &TargetContext) -> PreflightReport {
        let mut reasons = Vec::new();
        let mut decision = PolicyDecision::Allowed;
        let mut escalate = |next: PolicyDecision, reason: String, reasons: &mut Vec<String>| {
            let rank = |d: PolicyDecision| match d {
                PolicyDecision::Allowed => 0,
                PolicyDecision::NeedsApproval => 1,
                PolicyDecision::Denied => 2,
                PolicyDecision::RequireTakeover => 3,
            };
            if rank(next) > rank(decision) {
                decision = next;
            }
            if !reasons.contains(&reason) {
                reasons.push(reason);
            }
        };

        if actions.len() > self.max_steps {
            escalate(
                PolicyDecision::Denied,
                format!(
                    "batch of {} actions exceeds max_steps {}",
                    actions.len(),
                    self.max_steps
                ),
                &mut reasons,
            );
        }
        if is_sensitive_target(target) {
            escalate(
                PolicyDecision::RequireTakeover,
                "sensitive credential/payment target requires human takeover".to_string(),
                &mut reasons,
            );
        } else {
            if !self.app_allowed(&target.app_name) {
                escalate(
                    PolicyDecision::Denied,
                    format!("app '{}' is not in the allowlist", target.app_name),
                    &mut reasons,
                );
            }
            if !self.domain_allowed(target.domain.as_deref()) {
                escalate(
                    PolicyDecision::Denied,
                    format!(
                        "domain '{}' is not in the allowlist",
                        target.domain.as_deref().unwrap_or("")
                    ),
                    &mut reasons,
                );
            }
            if self.mode_for(&target.app_name) == AppApprovalMode::Disabled {
                escalate(
                    PolicyDecision::Denied,
                    format!("app '{}' is disabled by policy", target.app_name),
                    &mut reasons,
                );
            }
        }
        for action in actions {
            if self.evaluate(action, target) == PolicyDecision::NeedsApproval {
                escalate(
                    PolicyDecision::NeedsApproval,
                    "mutating actions require approval under ask_every_time".to_string(),
                    &mut reasons,
                );
            }
        }

        PreflightReport {
            decision,
            reasons,
            mutating_count: actions
                .iter()
                .filter(|a| a.tier() == ActionTier::Mutating)
                .count(),
            readonly_count: actions
                .iter()
                .filter(|a| a.tier() == ActionTier::ReadOnly)
                .count(),
        }
    }
}

/// One captured screenshot frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenshotFrame {
    /// Frame width in physical pixels.
    pub width: u32,
    /// Frame height in physical pixels.
    pub height: u32,
    /// Raw frame bytes (format is driver-defined; dry-run uses a synthetic
    /// deterministic payload).
    pub bytes: Vec<u8>,
}

impl ScreenshotFrame {
    /// FNV-1a 64-bit hash of the frame bytes — the same digest the session
    /// DAG uses — for before/after verification records.
    pub fn hash(&self) -> u64 {
        fnv1a64(&self.bytes)
    }
}

/// The OS boundary for Computer Use. A live implementation (Win32 capture +
/// input injection) is out of scope for v2.7.0; only [`DryRunDriver`] ships.
pub trait DesktopDriver {
    /// Capture the current screen.
    fn capture_screenshot(&mut self) -> Result<ScreenshotFrame, ComputerUseError>;
    /// Execute one already-validated, already-approved action.
    fn execute_action(&mut self, action: &ComputerAction) -> Result<(), ComputerUseError>;
    /// The target the driver currently sees.
    fn active_target(&self) -> TargetContext;
}

/// Deterministic driver that records actions and **never touches the OS**.
///
/// Screenshot payloads derive from an internal frame counter that increments
/// on every capture and every executed action, so the frame after a mutating
/// action deterministically differs from the frame before it.
#[derive(Debug, Clone)]
pub struct DryRunDriver {
    /// The simulated active target.
    pub target: TargetContext,
    /// Every action passed to `execute_action`, in order (including a call
    /// that was made to fail via `fail_on_action_index`).
    pub executed: Vec<ComputerAction>,
    /// Number of screenshots captured so far.
    pub captures: usize,
    /// Test hook: the zero-based `execute_action` call index that should
    /// fail with [`ComputerUseError::DriverFailed`].
    pub fail_on_action_index: Option<usize>,
    frame_counter: u64,
    execute_calls: usize,
}

impl DryRunDriver {
    /// A dry-run driver pointed at `target`.
    pub fn new(target: TargetContext) -> Self {
        Self {
            target,
            executed: Vec::new(),
            captures: 0,
            fail_on_action_index: None,
            frame_counter: 0,
            execute_calls: 0,
        }
    }

    /// Builder: make the `execute_action` call with index `idx` fail.
    pub fn with_failure_at(mut self, idx: usize) -> Self {
        self.fail_on_action_index = Some(idx);
        self
    }

    fn next_frame(&mut self) -> ScreenshotFrame {
        self.frame_counter += 1;
        ScreenshotFrame {
            width: 1920,
            height: 1080,
            bytes: format!("dry-run-frame-{}", self.frame_counter).into_bytes(),
        }
    }
}

impl DesktopDriver for DryRunDriver {
    fn capture_screenshot(&mut self) -> Result<ScreenshotFrame, ComputerUseError> {
        self.captures += 1;
        Ok(self.next_frame())
    }

    fn execute_action(&mut self, action: &ComputerAction) -> Result<(), ComputerUseError> {
        let call = self.execute_calls;
        self.execute_calls += 1;
        self.executed.push(action.clone());
        // Executing an action changes the simulated screen, so the next
        // captured frame must differ from the previous one.
        self.frame_counter += 1;
        if self.fail_on_action_index == Some(call) {
            return Err(ComputerUseError::DriverFailed(format!(
                "simulated failure at action call {call}"
            )));
        }
        Ok(())
    }

    fn active_target(&self) -> TargetContext {
        self.target.clone()
    }
}

/// One append-only audit record for an attempted action.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuditEntry {
    /// Milliseconds since the batch started.
    pub timestamp_ms: u64,
    /// The action, serialized as JSON (falls back to its `Debug` form).
    pub action: String,
    /// Target application name.
    pub target_app: String,
    /// Target window title.
    pub window_title: String,
    /// Physical primary coordinates of the action, when it has a point.
    pub coordinates: Option<(i32, i32)>,
    /// Decision that governed this entry (`allowed`, `takeover`,
    /// `screenshot_skipped_takeover`, `driver_failed`, ...).
    pub decision: String,
    /// Who approved the batch, when approval was granted.
    pub approver: Option<String>,
    /// True only when post-action screenshot verification succeeded (or the
    /// action was itself a successful screenshot).
    pub verified: bool,
    /// Frame hash captured before a mutating action, when verification ran.
    pub before_hash: Option<u64>,
    /// Frame hash captured after the action, when verification ran.
    pub after_hash: Option<u64>,
}

/// Serialize audit entries as JSONL (one JSON object per line).
pub fn to_jsonl(entries: &[AuditEntry]) -> String {
    let mut out = String::new();
    for entry in entries {
        if let Ok(line) = serde_json::to_string(entry) {
            out.push_str(&line);
            out.push('\n');
        }
    }
    out
}

/// Parse JSONL audit entries back (blank lines are ignored).
pub fn from_jsonl(text: &str) -> Result<Vec<AuditEntry>, ComputerUseError> {
    let mut entries = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let entry: AuditEntry = serde_json::from_str(line).map_err(|e| {
            ComputerUseError::InvalidAction(format!("invalid audit JSONL line: {e}"))
        })?;
        entries.push(entry);
    }
    Ok(entries)
}

/// Append audit entries to a JSONL file, creating parent directories and
/// the file when needed. Append-safe: existing records are never rewritten,
/// which is what makes the log append-only (`.ai/computer_use_audit.jsonl`
/// is the conventional location).
pub fn append_audit_jsonl(path: &Path, entries: &[AuditEntry]) -> Result<(), ComputerUseError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| {
                ComputerUseError::DriverFailed(format!("cannot create audit dir: {e}"))
            })?;
        }
    }
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| ComputerUseError::DriverFailed(format!("cannot open audit log: {e}")))?;
    file.write_all(to_jsonl(entries).as_bytes())
        .and_then(|()| file.flush())
        .map_err(|e| ComputerUseError::DriverFailed(format!("cannot write audit log: {e}")))
}

/// Outcome of a batch that was not rejected before execution.
#[derive(Debug, Clone, PartialEq)]
pub struct BatchReport {
    /// Actions successfully executed (skipped screenshots do not count).
    pub executed: usize,
    /// Why the batch stopped early, when it did (`aborted`,
    /// `needs_approval`, `takeover_required`, `cost_limit`,
    /// `duration_limit`, `driver_failed: ...`, `verification_failed`).
    pub stopped_reason: Option<String>,
    /// One audit entry per attempted action.
    pub audit: Vec<AuditEntry>,
    /// True when the batch entered (or required) takeover mode.
    pub in_takeover: bool,
    /// Number of actions with successful post-action verification.
    pub verified_count: usize,
}

/// Executes validated batches through a [`DesktopDriver`] under a
/// read-only [`SafetyPolicy`]. See the module docs for the
/// prompt-injection boundary this `&SafetyPolicy` signature enforces.
#[derive(Debug)]
pub struct ComputerUseRunner {
    started: Instant,
}

impl Default for ComputerUseRunner {
    fn default() -> Self {
        Self::new()
    }
}

impl ComputerUseRunner {
    /// A runner whose real-time duration budget starts now.
    pub fn new() -> Self {
        Self {
            started: Instant::now(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn entry(
        &self,
        action: &ComputerAction,
        target: &TargetContext,
        coordinates: Option<(i32, i32)>,
        decision: &str,
        approver: Option<&str>,
        verified: bool,
        before_hash: Option<u64>,
        after_hash: Option<u64>,
    ) -> AuditEntry {
        AuditEntry {
            timestamp_ms: self.started.elapsed().as_millis() as u64,
            action: serde_json::to_string(action).unwrap_or_else(|_| format!("{action:?}")),
            target_app: target.app_name.clone(),
            window_title: target.window_title.clone(),
            coordinates,
            decision: decision.to_string(),
            approver: approver.map(str::to_string),
            verified,
            before_hash,
            after_hash,
        }
    }

    /// Run one ordered batch, fail-closed.
    ///
    /// Pre-execution validation errors return `Err` with **no** driver calls:
    /// step limit, invalid coordinates/structure, and policy denial.
    /// Takeover-required and unapproved batches return an `Ok` report with
    /// `executed == 0`. During execution the batch stops at the first driver
    /// failure, verification failure, budget exhaustion, or kill-switch
    /// signal, returning the report (and its audit trail) accumulated so far.
    ///
    /// Verification: every executed mutating action is bracketed by
    /// screenshots; an action is `verified` only when the after-capture
    /// succeeds — a model's claim is never trusted. While in takeover, no
    /// screenshots are captured at all and non-takeover actions are skipped.
    #[allow(clippy::too_many_arguments)]
    pub fn run_batch(
        &self,
        driver: &mut dyn DesktopDriver,
        policy: &SafetyPolicy,
        actions: &[ComputerAction],
        target: &TargetContext,
        approved: bool,
        approver: Option<&str>,
        aborted: &AtomicBool,
        scale: &ScreenshotScale,
        bounds: &ScreenRect,
    ) -> Result<BatchReport, ComputerUseError> {
        // --- Pre-flight: nothing executes before every gate passes. ---
        if actions.len() > policy.max_steps {
            return Err(ComputerUseError::StepLimitExceeded);
        }
        // Coordinate/structure validation for the whole batch, up front.
        let mut physical_points: Vec<Option<PhysicalPoint>> = Vec::with_capacity(actions.len());
        for action in actions {
            physical_points.push(action.validate(scale, bounds)?);
        }

        let preflight = policy.preflight(actions, target);
        match preflight.decision {
            PolicyDecision::Denied => {
                return Err(ComputerUseError::PolicyDenied(preflight.reasons.join("; ")));
            }
            PolicyDecision::RequireTakeover => {
                let mut audit = Vec::new();
                if let Some(first) = actions.first() {
                    audit.push(self.entry(
                        first,
                        target,
                        None,
                        "takeover_required",
                        None,
                        false,
                        None,
                        None,
                    ));
                }
                return Ok(BatchReport {
                    executed: 0,
                    stopped_reason: Some("takeover_required".to_string()),
                    audit,
                    in_takeover: true,
                    verified_count: 0,
                });
            }
            PolicyDecision::NeedsApproval if !approved => {
                return Ok(BatchReport {
                    executed: 0,
                    stopped_reason: Some("needs_approval".to_string()),
                    audit: Vec::new(),
                    in_takeover: false,
                    verified_count: 0,
                });
            }
            _ => {}
        }

        // --- Ordered execution: stop at the first failure or signal. ---
        let mut report = BatchReport {
            executed: 0,
            stopped_reason: None,
            audit: Vec::new(),
            in_takeover: false,
            verified_count: 0,
        };
        let mut virtual_elapsed_ms: u64 = 0;
        let approver = if approved { approver } else { None };

        for (index, action) in actions.iter().enumerate() {
            if aborted.load(Ordering::SeqCst) {
                report.stopped_reason = Some("aborted".to_string());
                break;
            }
            if self.started.elapsed().as_millis() as u64 > policy.max_duration_ms {
                report.stopped_reason = Some("duration_limit".to_string());
                break;
            }
            if policy.cost_per_action_micros > 0
                && (report.executed as u64 + 1) * policy.cost_per_action_micros
                    > policy.max_cost_micros
            {
                report.stopped_reason = Some("cost_limit".to_string());
                break;
            }

            let coordinates = physical_points[index].map(|p| (p.x, p.y));

            if action.is_takeover() {
                report.in_takeover = true;
                report.executed += 1;
                report.audit.push(self.entry(
                    action,
                    target,
                    coordinates,
                    "takeover",
                    approver,
                    false,
                    None,
                    None,
                ));
                continue;
            }

            if report.in_takeover {
                // While the human holds control the agent neither acts nor
                // screenshots; every remaining action is skipped + audited.
                let decision = if matches!(action, ComputerAction::Screenshot) {
                    "screenshot_skipped_takeover"
                } else {
                    "skipped_takeover"
                };
                report.audit.push(self.entry(
                    action,
                    target,
                    coordinates,
                    decision,
                    approver,
                    false,
                    None,
                    None,
                ));
                continue;
            }

            match action {
                ComputerAction::Screenshot => match driver.capture_screenshot() {
                    Ok(frame) => {
                        let hash = frame.hash();
                        report.executed += 1;
                        report.verified_count += 1;
                        report.audit.push(self.entry(
                            action,
                            target,
                            coordinates,
                            "allowed",
                            approver,
                            true,
                            None,
                            Some(hash),
                        ));
                    }
                    Err(e) => {
                        report.audit.push(self.entry(
                            action,
                            target,
                            coordinates,
                            "driver_failed",
                            approver,
                            false,
                            None,
                            None,
                        ));
                        report.stopped_reason = Some(format!("driver_failed: {e}"));
                        break;
                    }
                },
                ComputerAction::Wait { ms } => {
                    if let Err(e) = driver.execute_action(action) {
                        report.audit.push(self.entry(
                            action,
                            target,
                            coordinates,
                            "driver_failed",
                            approver,
                            false,
                            None,
                            None,
                        ));
                        report.stopped_reason = Some(format!("driver_failed: {e}"));
                        break;
                    }
                    report.executed += 1;
                    virtual_elapsed_ms = virtual_elapsed_ms.saturating_add(*ms);
                    report.audit.push(self.entry(
                        action,
                        target,
                        coordinates,
                        "allowed",
                        approver,
                        false,
                        None,
                        None,
                    ));
                    if virtual_elapsed_ms > policy.max_duration_ms {
                        report.stopped_reason = Some("duration_limit".to_string());
                        break;
                    }
                }
                _ if action.tier() == ActionTier::ReadOnly => {
                    // Move: executed, no verification screenshot required.
                    if let Err(e) = driver.execute_action(action) {
                        report.audit.push(self.entry(
                            action,
                            target,
                            coordinates,
                            "driver_failed",
                            approver,
                            false,
                            None,
                            None,
                        ));
                        report.stopped_reason = Some(format!("driver_failed: {e}"));
                        break;
                    }
                    report.executed += 1;
                    report.audit.push(self.entry(
                        action,
                        target,
                        coordinates,
                        "allowed",
                        approver,
                        false,
                        None,
                        None,
                    ));
                }
                _ => {
                    // Mutating: bracket with verification screenshots.
                    let before = match driver.capture_screenshot() {
                        Ok(frame) => Some(frame.hash()),
                        Err(_) => None,
                    };
                    if let Err(e) = driver.execute_action(action) {
                        report.audit.push(self.entry(
                            action,
                            target,
                            coordinates,
                            "driver_failed",
                            approver,
                            false,
                            before,
                            None,
                        ));
                        report.stopped_reason = Some(format!("driver_failed: {e}"));
                        break;
                    }
                    report.executed += 1;
                    match driver.capture_screenshot() {
                        Ok(frame) => {
                            let after = frame.hash();
                            report.verified_count += 1;
                            report.audit.push(self.entry(
                                action,
                                target,
                                coordinates,
                                "allowed",
                                approver,
                                true,
                                before,
                                Some(after),
                            ));
                        }
                        Err(_) => {
                            report.audit.push(self.entry(
                                action,
                                target,
                                coordinates,
                                "verification_failed",
                                approver,
                                false,
                                before,
                                None,
                            ));
                            report.stopped_reason = Some("verification_failed".to_string());
                            break;
                        }
                    }
                }
            }
        }

        Ok(report)
    }
}
