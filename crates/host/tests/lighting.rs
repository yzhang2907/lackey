//! Per-layer backlight: field round trips, version, validation, effective backlight resolution,
//! mapping to the device record.
use lackey_host::{
    Error, HostAction, HostKeymap, HostLayer, LayerLighting, LightEffect, LightMode,
};
use lackey_proto::{IndicatorLight, Lighting};

fn effects(mode: LightMode, brightness: u8) -> LayerLighting {
    LayerLighting {
        lights: [LightEffect { mode, brightness }; 4],
    }
}

#[test]
fn files_without_lighting_round_trip_unchanged() {
    let map = HostKeymap::default_keymap();
    let json = String::from_utf8(map.to_json().unwrap()).unwrap();
    assert!(!json.contains("lighting"));
    let back = HostKeymap::from_json(json.as_bytes()).unwrap();
    assert_eq!(back.lighting, None);
    assert_eq!(back.version, HostKeymap::VERSION);
}

#[test]
fn lighting_round_trips_and_requires_version_6() {
    let mut map = HostKeymap::default_keymap();
    map.lighting = Some(effects(LightMode::Solid, 14));
    map.controls[0].press_action = Some(HostAction::MomentaryLayer(1));
    map.layers.push(HostLayer {
        id: 1,
        controls: Vec::new(),
        lighting: Some(effects(LightMode::Breathe, 20)),
    });
    assert_eq!(map.version, 6);
    let json = map.to_json().unwrap();
    let text = String::from_utf8(json.clone()).unwrap();
    assert!(text.contains("\"mode\": \"breathe\"") || text.contains("\"mode\":\"breathe\""));
    let back = HostKeymap::from_json(&json).unwrap();
    assert_eq!(back.lighting, map.lighting);
    assert_eq!(back.layers[0].lighting, map.layers[0].lighting);
}

#[test]
fn brightness_above_20_is_rejected() {
    let mut map = HostKeymap::default_keymap();
    map.lighting = Some(effects(LightMode::Solid, 21));
    assert!(matches!(map.validate(), Err(Error::InvalidLighting)));
    let json = br#"{"version":6,"controls":[],"lighting":{"lights":[{"mode":"solid","brightness":3}]},"doublePressWindow":0.25,"longPressThreshold":0.5}"#;
    assert!(
        matches!(
            HostKeymap::from_json(json),
            Err(Error::InvalidLightingCount)
        ),
        "a record with three lights must be rejected"
    );
    // The text follows the UI language, and is English when none is set
    assert_eq!(
        Error::InvalidLightingCount.to_string(),
        "The light settings of a layer must include all four lights."
    );
}

#[test]
fn effective_lighting_picks_highest_active_layer_with_a_record() {
    let mut map = HostKeymap::default_keymap();
    map.controls[0].press_action = Some(HostAction::MomentaryLayer(1));
    map.controls[1].press_action = Some(HostAction::MomentaryLayer(3));
    map.layers.push(HostLayer {
        id: 1,
        controls: Vec::new(),
        lighting: Some(effects(LightMode::Breathe, 5)),
    });
    map.layers.push(HostLayer {
        id: 3,
        controls: Vec::new(),
        lighting: None,
    });
    assert_eq!(
        map.effective_lighting(&[]),
        None,
        "no record on Layer 0 → leave the lights alone"
    );
    assert_eq!(
        map.effective_lighting(&[3]),
        None,
        "no record on Layer 3 and none on Layer 0"
    );
    assert_eq!(
        map.effective_lighting(&[1, 3]).unwrap().lights[0].brightness,
        5
    );
    map.lighting = Some(effects(LightMode::Solid, 9));
    assert_eq!(
        map.effective_lighting(&[3]).unwrap().lights[0].brightness,
        9,
        "no record on Layer 3 → back to Layer 0"
    );
    assert_eq!(
        map.effective_lighting(&[1]).unwrap().lights[0].brightness,
        5
    );
}

#[test]
fn device_mapping_sets_work_time_255_for_lit_lights_and_keeps_breathe_level() {
    let current = Lighting {
        mode: 2,
        brightness: 14,
        lights: [IndicatorLight {
            kind: 1,
            work_time: 7,
            breathe_level: 3,
            breathe_brightness: 1,
            always_on_brightness: 2,
        }; 4],
    };
    let mut want = effects(LightMode::Breathe, 20);
    want.lights[3] = LightEffect {
        mode: LightMode::Off,
        brightness: 0,
    };
    let out = want.device_lighting(&current);
    assert_eq!(out.mode, 2);
    assert_eq!(out.brightness, 14);
    assert_eq!(
        out.lights[0],
        IndicatorLight {
            kind: 2,
            work_time: 255,
            breathe_level: 3,
            breathe_brightness: 20,
            always_on_brightness: 20
        }
    );
    assert_eq!(out.lights[3].kind, 0);
    assert_eq!(
        out.lights[3].work_time, 7,
        "a light that is off keeps its work time"
    );
    assert_eq!(out.lights[3].always_on_brightness, 0);
    // The global mode is the master switch on the Lights page: the mapping does not touch it (the
    // runtime writes the per-layer backlight only in "working" mode).
    let dark = Lighting {
        mode: 1,
        ..current.clone()
    };
    assert_eq!(want.device_lighting(&dark).mode, 1);
    let all_off = LayerLighting {
        lights: [LightEffect {
            mode: LightMode::Off,
            brightness: 0,
        }; 4],
    };
    let mapped = all_off.device_lighting(&dark);
    assert_eq!(
        mapped.mode, 1,
        "an all-off record does not touch the global mode either"
    );
    assert!(
        mapped.lights.iter().all(|l| l.kind == 0),
        "all four lights have kind=0"
    );
}

#[test]
fn example_layer_backlight_parses() {
    let bytes = include_bytes!("../../../docs/examples/layer-backlight.json");
    let map = HostKeymap::from_json(bytes).unwrap();
    assert_eq!(map.version, 6);
    assert_eq!(
        map.effective_lighting(&[1]).unwrap().lights[0].mode,
        LightMode::Breathe
    );
    assert_eq!(
        map.effective_lighting(&[]).unwrap().lights[0].mode,
        LightMode::Solid
    );
}

#[test]
fn triggers_are_solid_while_active_and_off_otherwise() {
    use LightMode::{Breathe, Off, Press, Solid, ToggleHold};
    let lighting = LayerLighting {
        lights: [Press, ToggleHold, Breathe, Press].map(|mode| LightEffect {
            mode,
            brightness: 12,
        }),
    };
    let shown = |pressed: &[u8], held: &[u8]| lighting.resolve(pressed, held, false).lights;
    assert_eq!(shown(&[], &[]).map(|l| l.mode), [Off, Off, Breathe, Off]);
    assert_eq!(
        shown(&[0, 1, 2], &[0]).map(|l| l.mode),
        [Off, Off, Breathe, Off],
        "key 1 has no visible light"
    );
    assert_eq!(
        shown(&[3], &[1, 2]).map(|l| l.mode),
        [Off, Solid, Breathe, Solid]
    );
    assert!(shown(&[], &[]).iter().all(|l| l.brightness == 12));
}

#[test]
fn turn_is_solid_only_while_the_knob_turns() {
    use LightMode::{Off, Solid};
    let lighting = effects(LightMode::Turn, 20);
    let shown = |turning| lighting.resolve(&[3], &[3], turning).lights.map(|l| l.mode);
    assert_eq!(shown(false), [Off; 4]);
    assert_eq!(shown(true), [Off, Solid, Solid, Solid]);
}

#[test]
fn triggers_round_trip_by_name() {
    let mut map = HostKeymap::default_keymap();
    let mut lighting = effects(LightMode::Press, 20);
    lighting.lights[1].mode = LightMode::ToggleHold;
    lighting.lights[3].mode = LightMode::Turn;
    map.lighting = Some(lighting);
    let json = String::from_utf8(map.to_json().unwrap()).unwrap();
    for name in ["press", "toggleHold", "turn"] {
        assert!(json.contains(&format!(r#""mode":"{name}""#)), "{name}");
    }
    let back = HostKeymap::from_json(json.as_bytes()).unwrap();
    assert_eq!(back.lighting, Some(lighting));
}
