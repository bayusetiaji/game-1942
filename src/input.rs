use gilrs::{Axis, Button, EventType, GamepadId, Gilrs};
use macroquad::prelude::*;
use std::collections::HashSet;

/// Frame-level snapshot of every action the game cares about. Keyboard and
/// gamepad are merged here so the rest of the game never needs to know which
/// device produced the input.
#[derive(Clone, Copy, Default)]
pub struct InputSnapshot {
    pub move_x: f32,
    pub move_y: f32,
    pub fire: bool,
    pub loop_pressed: bool,
    pub pause_pressed: bool,
    pub mute_pressed: bool,
    pub confirm_pressed: bool,
    /// Confirm used only by the game-over menu. Fire buttons are excluded so a
    /// held/tapped A cannot skip the final score screen.
    pub new_game_pressed: bool,
    pub back_pressed: bool,
    /// Only meaningful for player 2: join/leave the score race.
    pub join_pressed: bool,
    pub leave_pressed: bool,
}

/// Gamepad layout mapping (standard SDL/gilrs names):
/// - D-pad / left stick: move
/// - South/East + right shoulder/trigger: fire (SNES A/B + RB/RT)
/// - West/North + left shoulder/trigger: loop (SNES X/Y + LB/LT)
/// - Start: pause / confirm (P1), join race (P2)
/// - Select: mute (P1), leave race (P2)
/// - Home (Mode): back to title
///
/// SNES clones often map physical A to `East` and B to `South`, so both face
/// buttons on that side fire regardless of driver mapping. Same for X/Y loop.
const FIRE_BUTTONS: [Button; 4] = [
    Button::South,
    Button::East,
    Button::RightTrigger,
    Button::RightTrigger2,
];
const LOOP_BUTTONS: [Button; 4] = [
    Button::West,
    Button::North,
    Button::LeftTrigger,
    Button::LeftTrigger2,
];
const ALL_BUTTONS: [Button; 15] = [
    Button::South,
    Button::East,
    Button::West,
    Button::North,
    Button::LeftTrigger,
    Button::LeftTrigger2,
    Button::RightTrigger,
    Button::RightTrigger2,
    Button::Start,
    Button::Select,
    Button::Mode,
    Button::DPadLeft,
    Button::DPadRight,
    Button::DPadUp,
    Button::DPadDown,
];

#[derive(Default)]
struct PadState {
    id: Option<GamepadId>,
    prev_buttons: HashSet<Button>,
    grace: f32,
}

pub struct GameInput {
    gilrs: Option<Gilrs>,
    /// Slot 0 is always player 1; slot 1 is the optional player 2.
    pads: [PadState; 2],
    debug: bool,
    last_debug: String,
    pub snapshots: [InputSnapshot; 2],
}

impl GameInput {
    pub fn new() -> Self {
        let gilrs = match Gilrs::new() {
            Ok(gilrs) => Some(gilrs),
            Err(err) => {
                // Keyboard still works when no gamepad backend is available.
                eprintln!("Gamepad unavailable: {err}");
                None
            }
        };
        Self {
            gilrs,
            pads: [PadState::default(), PadState::default()],
            debug: std::env::var_os("GAME1942_PAD_DEBUG").is_some(),
            last_debug: String::new(),
            snapshots: [InputSnapshot::default(), InputSnapshot::default()],
        }
    }

    /// Polls keyboard and up to two gamepads once per frame. `p2_active`
    /// switches P1 from the legacy all-keyboard layout to the 2P-safe layout.
    pub fn poll(&mut self, p2_active: bool) {
        let frame = get_frame_time().min(0.1);
        for state in &mut self.pads {
            state.grace = (state.grace - frame).max(0.0);
        }

        if let Some(gilrs) = self.gilrs.as_mut() {
            while let Some(event) = gilrs.next_event() {
                if self.debug && !matches!(event.event, EventType::Dropped) {
                    eprintln!("PAD EVENT {}: {:?}", event.id, event.event);
                }
                match event.event {
                    EventType::Connected
                    | EventType::ButtonPressed(_, _)
                    | EventType::ButtonChanged(_, _, _)
                    | EventType::AxisChanged(_, _, _) => {
                        let id = event.id;
                        if !self.pads.iter().any(|s| s.id == Some(id)) {
                            if let Some(slot) = self.pads.iter_mut().find(|s| s.id.is_none()) {
                                slot.id = Some(id);
                                slot.grace = 0.5;
                            }
                        }
                    }
                    EventType::Disconnected => {
                        for state in &mut self.pads {
                            if state.id == Some(event.id) {
                                state.id = None;
                                state.prev_buttons.clear();
                            }
                        }
                    }
                    _ => {}
                }
            }
        }

        // Keep assignments stable across frames and fill free slots in order.
        if let Some(gilrs) = self.gilrs.as_ref() {
            let connected: Vec<GamepadId> = gilrs.gamepads().map(|(id, _)| id).collect();
            let mut used: Vec<GamepadId> = Vec::new();
            for state in &mut self.pads {
                if let Some(id) = state.id {
                    if connected.contains(&id) && !used.contains(&id) {
                        used.push(id);
                        continue;
                    }
                    state.id = None;
                    state.prev_buttons.clear();
                }
                if let Some(&id) = connected.iter().find(|id| !used.contains(id)) {
                    state.id = Some(id);
                    state.grace = state.grace.max(0.5);
                    used.push(id);
                }
            }
        }

        // P1 keeps the original layout while alone. Once P2 joins, arrows are
        // reserved for P2 and P1 uses WASD/F/G only.
        let mut p1 = InputSnapshot {
            move_x: axis(is_key_down(KeyCode::Left) || is_key_down(KeyCode::A), -1.0)
                + axis(is_key_down(KeyCode::Right) || is_key_down(KeyCode::D), 1.0),
            move_y: axis(is_key_down(KeyCode::Up) || is_key_down(KeyCode::W), -1.0)
                + axis(is_key_down(KeyCode::Down) || is_key_down(KeyCode::S), 1.0),
            fire: is_key_down(KeyCode::Space) || is_key_down(KeyCode::J),
            loop_pressed: is_key_pressed(KeyCode::LeftShift)
                || is_key_pressed(KeyCode::RightShift)
                || is_key_pressed(KeyCode::X)
                || is_key_pressed(KeyCode::Z),
            pause_pressed: is_key_pressed(KeyCode::P),
            mute_pressed: is_key_pressed(KeyCode::M),
            confirm_pressed: is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space),
            new_game_pressed: is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::R),
            back_pressed: is_key_pressed(KeyCode::Escape),
            ..Default::default()
        };
        if p2_active {
            p1.move_x = axis(is_key_down(KeyCode::A), -1.0) + axis(is_key_down(KeyCode::D), 1.0);
            p1.move_y = axis(is_key_down(KeyCode::W), -1.0) + axis(is_key_down(KeyCode::S), 1.0);
            p1.fire =
                is_key_down(KeyCode::Space) || is_key_down(KeyCode::J) || is_key_down(KeyCode::F);
            p1.loop_pressed = is_key_pressed(KeyCode::LeftShift)
                || is_key_pressed(KeyCode::RightShift)
                || is_key_pressed(KeyCode::X)
                || is_key_pressed(KeyCode::Z)
                || is_key_pressed(KeyCode::G);
        }

        // P2 keyboard layout stays live even before joining so `2` can start
        // the race. The game ignores its movement/fire until P2 exists.
        let p2 = InputSnapshot {
            move_x: axis(is_key_down(KeyCode::Left), -1.0) + axis(is_key_down(KeyCode::Right), 1.0),
            move_y: axis(is_key_down(KeyCode::Up), -1.0) + axis(is_key_down(KeyCode::Down), 1.0),
            fire: is_key_down(KeyCode::Slash),
            loop_pressed: is_key_pressed(KeyCode::Period),
            pause_pressed: is_key_pressed(KeyCode::P),
            mute_pressed: is_key_pressed(KeyCode::M),
            confirm_pressed: is_key_pressed(KeyCode::Enter),
            new_game_pressed: is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::R),
            back_pressed: is_key_pressed(KeyCode::Escape),
            join_pressed: is_key_pressed(KeyCode::Key2),
            leave_pressed: is_key_pressed(KeyCode::Key0),
        };
        let mut snapshots = [p1, p2];

        let mut debug_lines = Vec::new();
        if let Some(gilrs) = self.gilrs.as_ref() {
            for (i, state) in self.pads.iter_mut().enumerate() {
                let line = apply_pad(gilrs, state, &mut snapshots[i], i, p2_active, self.debug);
                if let Some(line) = line {
                    debug_lines.push(line);
                }
                snapshots[i].move_x = snapshots[i].move_x.clamp(-1.0, 1.0);
                snapshots[i].move_y = snapshots[i].move_y.clamp(-1.0, 1.0);
            }
        }
        snapshots[0].move_x = snapshots[0].move_x.clamp(-1.0, 1.0);
        snapshots[0].move_y = snapshots[0].move_y.clamp(-1.0, 1.0);
        snapshots[1].move_x = snapshots[1].move_x.clamp(-1.0, 1.0);
        snapshots[1].move_y = snapshots[1].move_y.clamp(-1.0, 1.0);

        self.snapshots = snapshots;

        if self.debug {
            let joined = debug_lines.join(" | ");
            if joined != self.last_debug {
                eprintln!("{joined}");
                self.last_debug = joined;
            }
        }

        if let Some(gilrs) = self.gilrs.as_mut() {
            gilrs.inc();
        }
    }

    pub fn gamepad_count(&self) -> usize {
        self.gilrs
            .as_ref()
            .map_or(0, |gilrs| gilrs.gamepads().count())
    }
}

fn apply_pad(
    gilrs: &Gilrs,
    state: &mut PadState,
    input: &mut InputSnapshot,
    player: usize,
    p2_active: bool,
    debug: bool,
) -> Option<String> {
    let id = state.id?;
    let pad = gilrs.gamepad(id);

    let stick_x = deadzone(pad.value(Axis::LeftStickX));
    let stick_y = deadzone(pad.value(Axis::LeftStickY));
    let hat_x = deadzone(pad.value(Axis::DPadX));
    let hat_y = deadzone(pad.value(Axis::DPadY));

    // Screen Y grows downward. gilrs reports +1 = up for DPadY, and this
    // backend also reports +1 = up on the PS3 stick, so negate both.
    input.move_x += stick_x + hat_x;
    input.move_y -= stick_y + hat_y;

    let held: HashSet<Button> = ALL_BUTTONS
        .iter()
        .copied()
        .filter(|&button| pad.is_pressed(button))
        .collect();

    if held.contains(&Button::DPadLeft) {
        input.move_x -= 1.0;
    }
    if held.contains(&Button::DPadRight) {
        input.move_x += 1.0;
    }
    if held.contains(&Button::DPadUp) {
        input.move_y -= 1.0;
    }
    if held.contains(&Button::DPadDown) {
        input.move_y += 1.0;
    }

    input.fire |= held.iter().any(|b| FIRE_BUTTONS.contains(b));
    if state.grace <= 0.0 {
        input.loop_pressed |= any_just(&held, &state.prev_buttons, &LOOP_BUTTONS);
        if player == 0 {
            input.pause_pressed |= any_just(&held, &state.prev_buttons, &[Button::Start]);
            input.mute_pressed |= any_just(&held, &state.prev_buttons, &[Button::Select]);
            input.confirm_pressed |= any_just(
                &held,
                &state.prev_buttons,
                &[Button::Start, Button::South, Button::East],
            );
            input.new_game_pressed |= any_just(&held, &state.prev_buttons, &[Button::Start]);
            input.back_pressed |= any_just(&held, &state.prev_buttons, &[Button::Mode]);
        } else {
            input.join_pressed |= any_just(&held, &state.prev_buttons, &[Button::Start]);
            input.leave_pressed |= any_just(&held, &state.prev_buttons, &[Button::Select]);
            // Once P2 is racing, the same pad can pause or start a new game.
            // Before the join, Start must not leak into pause on that frame.
            if p2_active {
                input.pause_pressed |= any_just(&held, &state.prev_buttons, &[Button::Start]);
                input.confirm_pressed |= any_just(
                    &held,
                    &state.prev_buttons,
                    &[Button::Start, Button::South, Button::East],
                );
                input.new_game_pressed |= any_just(&held, &state.prev_buttons, &[Button::Start]);
                input.back_pressed |= any_just(&held, &state.prev_buttons, &[Button::Mode]);
            }
        }
    }

    let line = if debug {
        let mut names: Vec<&str> = held.iter().map(|b| button_name(*b)).collect();
        names.sort_unstable();
        Some(format!(
            "P{} {} grace={:.2} stick=({:.2},{:.2}) hat=({:.2},{:.2}) buttons={:?}",
            player + 1,
            pad.name(),
            state.grace,
            stick_x,
            stick_y,
            hat_x,
            hat_y,
            names
        ))
    } else {
        None
    };

    state.prev_buttons = held;
    line
}

fn axis(pressed: bool, value: f32) -> f32 {
    if pressed { value } else { 0.0 }
}

fn deadzone(value: f32) -> f32 {
    if value.abs() > 0.25 { value } else { 0.0 }
}

fn any_just(held: &HashSet<Button>, prev: &HashSet<Button>, buttons: &[Button]) -> bool {
    buttons
        .iter()
        .any(|&b| held.contains(&b) && !prev.contains(&b))
}

fn button_name(button: Button) -> &'static str {
    match button {
        Button::South => "South",
        Button::East => "East",
        Button::West => "West",
        Button::North => "North",
        Button::LeftTrigger => "LB",
        Button::LeftTrigger2 => "LT",
        Button::RightTrigger => "RB",
        Button::RightTrigger2 => "RT",
        Button::Start => "Start",
        Button::Select => "Select",
        Button::Mode => "Home",
        Button::DPadLeft => "DLeft",
        Button::DPadRight => "DRight",
        Button::DPadUp => "DUp",
        Button::DPadDown => "DDown",
        _ => "Other",
    }
}
