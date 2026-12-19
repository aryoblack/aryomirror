use serde::{Deserialize, Serialize};

pub const TYPE_INJECT_KEYCODE: u8 = 0;
pub const TYPE_INJECT_TEXT: u8 = 1;
pub const TYPE_INJECT_TOUCH_EVENT: u8 = 2;
pub const TYPE_INJECT_SCROLL_EVENT: u8 = 3;
pub const TYPE_BACK_OR_SCREEN_ON: u8 = 4;
pub const TYPE_SET_CLIPBOARD: u8 = 9;
pub const TYPE_SET_SCREEN_POWER_MODE: u8 = 10;
pub const TYPE_ROTATE_DEVICE: u8 = 11;

pub const POINTER_ID_MOUSE: u64 = u64::MAX; // -1i64 as u64

pub const ACTION_DOWN: u8 = 0;
pub const ACTION_UP: u8 = 1;
pub const ACTION_MOVE: u8 = 2;

pub const POWER_MODE_OFF: u8 = 0;
pub const POWER_MODE_NORMAL: u8 = 2;

pub const AKEYCODE_HOME: u32 = 3;
pub const AKEYCODE_BACK: u32 = 4;
pub const AKEYCODE_VOLUME_UP: u32 = 24;
pub const AKEYCODE_VOLUME_DOWN: u32 = 25;
pub const AKEYCODE_POWER: u32 = 26;
pub const AKEYCODE_APP_SWITCH: u32 = 187;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ControlMessage {
    InjectKeycode {
        action: u8,
        keycode: u32,
        repeat: u32,
        metastate: u32,
    },
    InjectText {
        text: String,
    },
    InjectTouch {
        action: u8,
        pointer_id: u64,
        x: i32,
        y: i32,
        screen_width: u16,
        screen_height: u16,
        pressure: u16,
        action_button: u32,
        buttons: u32,
    },
    InjectScroll {
        x: i32,
        y: i32,
        screen_width: u16,
        screen_height: u16,
        hscroll: i16,
        vscroll: i16,
        buttons: u32,
    },
    BackOrScreenOn {
        action: u8,
    },
    SetClipboard {
        sequence: u64,
        paste: bool,
        text: String,
    },
    SetScreenPowerMode {
        mode: u8,
    },
    RotateDevice,
}

/// Serializes a `ControlMessage` into the exact `Genymobile/scrcpy` v2.7 wire format.
pub fn serialize_control_message(msg: &ControlMessage) -> Vec<u8> {
    match msg {
        ControlMessage::InjectKeycode {
            action,
            keycode,
            repeat,
            metastate,
        } => {
            let mut buf = Vec::with_capacity(14);
            buf.push(TYPE_INJECT_KEYCODE);
            buf.push(*action);
            buf.extend_from_slice(&keycode.to_be_bytes());
            buf.extend_from_slice(&repeat.to_be_bytes());
            buf.extend_from_slice(&metastate.to_be_bytes());
            buf
        }
        ControlMessage::InjectText { text } => {
            let bytes = text.as_bytes();
            let len = bytes.len().min(300) as u32;
            let mut buf = Vec::with_capacity(5 + len as usize);
            buf.push(TYPE_INJECT_TEXT);
            buf.extend_from_slice(&len.to_be_bytes());
            buf.extend_from_slice(&bytes[..len as usize]);
            buf
        }
        ControlMessage::InjectTouch {
            action,
            pointer_id,
            x,
            y,
            screen_width,
            screen_height,
            pressure,
            action_button,
            buttons,
        } => {
            let mut buf = Vec::with_capacity(32);
            buf.push(TYPE_INJECT_TOUCH_EVENT);
            buf.push(*action);
            buf.extend_from_slice(&pointer_id.to_be_bytes());
            buf.extend_from_slice(&x.to_be_bytes());
            buf.extend_from_slice(&y.to_be_bytes());
            buf.extend_from_slice(&screen_width.to_be_bytes());
            buf.extend_from_slice(&screen_height.to_be_bytes());
            buf.extend_from_slice(&pressure.to_be_bytes());
            buf.extend_from_slice(&action_button.to_be_bytes());
            buf.extend_from_slice(&buttons.to_be_bytes());
            buf
        }
        ControlMessage::InjectScroll {
            x,
            y,
            screen_width,
            screen_height,
            hscroll,
            vscroll,
            buttons,
        } => {
            let mut buf = Vec::with_capacity(21);
            buf.push(TYPE_INJECT_SCROLL_EVENT);
            buf.extend_from_slice(&x.to_be_bytes());
            buf.extend_from_slice(&y.to_be_bytes());
            buf.extend_from_slice(&screen_width.to_be_bytes());
            buf.extend_from_slice(&screen_height.to_be_bytes());
            buf.extend_from_slice(&hscroll.to_be_bytes());
            buf.extend_from_slice(&vscroll.to_be_bytes());
            buf.extend_from_slice(&buttons.to_be_bytes());
            buf
        }
        ControlMessage::BackOrScreenOn { action } => vec![TYPE_BACK_OR_SCREEN_ON, *action],
        ControlMessage::SetClipboard {
            sequence,
            paste,
            text,
        } => {
            let bytes = text.as_bytes();
            let len = bytes.len().min(65536) as u32;
            let mut buf = Vec::with_capacity(14 + len as usize);
            buf.push(TYPE_SET_CLIPBOARD);
            buf.extend_from_slice(&sequence.to_be_bytes());
            buf.push(u8::from(*paste));
            buf.extend_from_slice(&len.to_be_bytes());
            buf.extend_from_slice(&bytes[..len as usize]);
            buf
        }
        ControlMessage::SetScreenPowerMode { mode } => vec![TYPE_SET_SCREEN_POWER_MODE, *mode],
        ControlMessage::RotateDevice => vec![TYPE_ROTATE_DEVICE],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_touch_event_32_bytes() {
        let bytes = serialize_control_message(&ControlMessage::InjectTouch {
            action: ACTION_DOWN,
            pointer_id: POINTER_ID_MOUSE,
            x: 540,
            y: 1200,
            screen_width: 1080,
            screen_height: 2400,
            pressure: 0xFFFF,
            action_button: 1,
            buttons: 1,
        });
        assert_eq!(bytes.len(), 32);
        assert_eq!(bytes[0], TYPE_INJECT_TOUCH_EVENT);
        assert_eq!(bytes[1], ACTION_DOWN);
        assert_eq!(i32::from_be_bytes(bytes[10..14].try_into().unwrap()), 540);
        assert_eq!(i32::from_be_bytes(bytes[14..18].try_into().unwrap()), 1200);
    }

    #[test]
    fn serializes_scroll_event_21_bytes() {
        let bytes = serialize_control_message(&ControlMessage::InjectScroll {
            x: 500,
            y: 800,
            screen_width: 1080,
            screen_height: 2400,
            hscroll: 0,
            vscroll: -16384,
            buttons: 0,
        });
        assert_eq!(bytes.len(), 21);
        assert_eq!(bytes[0], TYPE_INJECT_SCROLL_EVENT);
    }

    #[test]
    fn serializes_keycode_and_rotate() {
        let key_bytes = serialize_control_message(&ControlMessage::InjectKeycode {
            action: ACTION_DOWN,
            keycode: AKEYCODE_HOME,
            repeat: 0,
            metastate: 0,
        });
        assert_eq!(key_bytes.len(), 14);
        assert_eq!(key_bytes[0], TYPE_INJECT_KEYCODE);

        let rot_bytes = serialize_control_message(&ControlMessage::RotateDevice);
        assert_eq!(rot_bytes, vec![TYPE_ROTATE_DEVICE]);

        let clip_bytes = serialize_control_message(&ControlMessage::SetClipboard {
            sequence: 1,
            paste: true,
            text: "hello".to_string(),
        });
        assert_eq!(clip_bytes.len(), 19);
        assert_eq!(clip_bytes[0], TYPE_SET_CLIPBOARD);
        assert_eq!(clip_bytes[9], 1);
    }
}
