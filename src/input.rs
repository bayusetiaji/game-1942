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
    pub restart_pressed: bool,
    pub back_pressed: bool,
}

/// Gamepad layout mapping (standard SDL/gilrs names):
/// - D-pad / left stick: move
/// - South/East + right shoulder/trigger: fire (SNES A/B + RB/RT)
/// - West/North + left shoulder/trigger: loop (SNES X/Y + LB/LT)
/// - Start: pause / confirm
/// - Select: mute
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

pub struct GameInput {
    gilrs: Option<Gilrs>,
    active: Option<GamepadId>,
    prev_buttons: HashSet<Button>,
    pad_grace: f32,
    debug: bool,
    last_debug: String,
    pub snapshot: InputSnapshot,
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
            active: None,
            prev_buttons: HashSet::new(),
            pad_grace: 0.0,
            debug: std::env::var_os("GAME1942_PAD_DEBUG").is_some(),
            last_debug: String::new(),
            snapshot: InputSnapshot::default(),
        }
    }

    /// Polls both devices once per frame. Must be called before reading
    /// `snapshot`.
    pub fn poll(&mut self) {
        self.pad_grace = (self.pad_grace - get_frame_time().min(0.1)).max(0.0);

        if let Some(gilrs) = self.gilrs.as_mut() {
            while let Some(event) = gilrs.next_event() {
                if self.debug && !matches!(event.event, EventType::Dropped) {
                    eprintln!("PAD EVENT {}: {:?}", event.id, event.event);
                }
                match event.event {
                    EventType::Connected => {
                        self.active = Some(event.id);
                        // Ignore phantom presses some generic pads emit right
                        // after plug-in (Select/Mute is the usual victim).
                        self.pad_grace = 0.5;
                    }
                    EventType::Disconnected => {
                        if self.active == Some(event.id) {
                            self.active = None;
                        }
                    }
                    EventType::ButtonPressed(_, _)
                    | EventType::ButtonChanged(_, _, _)
                    | EventType::AxisChanged(_, _, _) => self.active = Some(event.id),
                    _ => {}
                }
            }
        }

        let mut input = InputSnapshot {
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
            restart_pressed: is_key_pressed(KeyCode::R),
            back_pressed: is_key_pressed(KeyCode::Escape),
        };

        let mut pad_debug = None;

        if let Some(gilrs) = self.gilrs.as_ref() {
            let active = self
                .active
                .filter(|id| gilrs.connected_gamepad(*id).is_some())
                .or_else(|| gilrs.gamepads().next().map(|(id, _)| id));

            if let Some(id) = active {
                let newly_active = self.active.is_none();
                self.active = Some(id);
                if newly_active {
                    self.pad_grace = self.pad_grace.max(0.5);
                }
                let pad = gilrs.gamepad(id);

                let stick_x = deadzone(pad.value(Axis::LeftStickX));
                let stick_y = deadzone(pad.value(Axis::LeftStickY));
                let hat_x = deadzone(pad.value(Axis::DPadX));
                let hat_y = deadzone(pad.value(Axis::DPadY));

                // Screen Y grows downward. gilrs reports +1 = up for DPadY,
                // and this backend also reports +1 = up on the PS3 stick, so
                // negate both to keep up = -1 for the player.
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
                if self.pad_grace <= 0.0 {
                    input.loop_pressed |= any_just(&held, &self.prev_buttons, &LOOP_BUTTONS);
                    input.pause_pressed |= any_just(&held, &self.prev_buttons, &[Button::Start]);
                    input.mute_pressed |= any_just(&held, &self.prev_buttons, &[Button::Select]);
                    input.confirm_pressed |= any_just(
                        &held,
                        &self.prev_buttons,
                        &[Button::Start, Button::South, Button::East],
                    );
                    input.restart_pressed |= any_just(
                        &held,
                        &self.prev_buttons,
                        &[Button::Start, Button::South, Button::East],
                    );
                    input.back_pressed |= any_just(&held, &self.prev_buttons, &[Button::Mode]);
                }

                if self.debug {
                    let mut names: Vec<&str> = held.iter().map(|b| button_name(*b)).collect();
                    names.sort_unstable();
                    pad_debug = Some(format!(
                        "PAD {} grace={:.2} stick=({:.2},{:.2}) hat=({:.2},{:.2}) buttons={:?}",
                        pad.name(),
                        self.pad_grace,
                        stick_x,
                        stick_y,
                        hat_x,
                        hat_y,
                        names
                    ));
                }

                self.prev_buttons = held;
            } else {
                self.prev_buttons.clear();
            }
        }

        input.move_x = input.move_x.clamp(-1.0, 1.0);
        input.move_y = input.move_y.clamp(-1.0, 1.0);
        self.snapshot = input;

        if let Some(line) = pad_debug {
            if line != self.last_debug {
                eprintln!("{line}");
                self.last_debug = line;
            }
        }

        if let Some(gilrs) = self.gilrs.as_mut() {
            gilrs.inc();
        }
    }

    pub fn has_gamepad(&self) -> bool {
        self.gilrs
            .as_ref()
            .map_or(false, |gilrs| gilrs.gamepads().next().is_some())
    }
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
