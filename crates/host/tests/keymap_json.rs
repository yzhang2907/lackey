//! Compatibility with olanzi's export format, and `HostKeymap` validation.

use lackey_host::{
    ApplicationTarget, ControlActionMap, Error, HostAction, HostKeymap, HostLayer, HostProfile,
    KeyEntry, LongPressBehavior, MacroStep, NamedHostAction,
};

fn keymap() -> HostKeymap {
    HostKeymap::default_keymap()
}

#[test]
fn device_migration_preserves_combos_and_sorts_controls() {
    let mut bindings: Vec<(u8, Vec<KeyEntry>)> = lackey_proto::Control::FACTORY_CODES
        .iter()
        .enumerate()
        .map(|(i, c)| (i as u8, vec![KeyEntry::new(*c)]))
        .collect();
    bindings[1].1 = vec![KeyEntry::new(0xE3), KeyEntry::new(0x06)];
    bindings.reverse();
    let map = HostKeymap::from_device_bindings(&bindings).unwrap();
    assert_eq!(
        map.controls.iter().map(|c| c.index).collect::<Vec<_>>(),
        (0..6).collect::<Vec<u8>>()
    );
    assert_eq!(
        map.controls[0].press,
        vec![KeyEntry::new(0)],
        "a lone 0x01 on the device means no key"
    );
    assert_eq!(
        map.controls[1].press,
        vec![KeyEntry::new(0xE3), KeyEntry::new(0x06)]
    );
    assert!(
        map.controls
            .iter()
            .all(|c| c.double_press.is_none() && c.long_press.is_none())
    );
    assert_eq!(
        (
            map.double_press_window,
            map.long_press_threshold,
            map.version
        ),
        (0.25, 0.5, 6)
    );
}

#[test]
fn every_control_must_occur_exactly_once() {
    for indices in [
        vec![0, 1, 2, 3, 4],
        vec![0, 1, 2, 3, 4, 4],
        vec![0, 1, 2, 3, 4, 6],
        (0..7).collect(),
    ] {
        let map = HostKeymap::new(
            indices
                .into_iter()
                .map(|i| ControlActionMap::new(i, vec![]))
                .collect(),
        );
        assert_eq!(map.validate(), Err(Error::InvalidControls));
    }
    let mut map = keymap();
    map.version = 99;
    assert_eq!(map.validate(), Err(Error::UnsupportedVersion));
}

#[test]
fn timing_rejects_nonfinite_out_of_range_and_inverted_windows() {
    for (d, l) in [
        (0.14, 0.5),
        (0.51, 1.0),
        (0.2, 0.29),
        (0.2, 2.01),
        (0.4, 0.4),
        (f64::NAN, 0.5),
        (0.25, f64::INFINITY),
    ] {
        let mut map = keymap();
        map.double_press_window = d;
        map.long_press_threshold = l;
        assert_eq!(map.validate(), Err(Error::InvalidTiming), "{d} {l}");
    }
    for (d, l) in [(0.15, 0.3), (0.5, 2.0)] {
        let mut map = keymap();
        map.double_press_window = d;
        map.long_press_threshold = l;
        assert!(map.validate().is_ok());
    }
}

#[test]
fn rotation_has_no_gestures_and_entries_are_validated() {
    for entries in [
        vec![KeyEntry {
            kind: 3,
            code: 0x28,
        }],
        vec![KeyEntry::new(0xFF)],
        vec![KeyEntry::new(4); 25],
    ] {
        for slot in 0..3 {
            let mut map = keymap();
            match slot {
                0 => map.controls[0].press = entries.clone(),
                1 => map.controls[0].double_press = Some(entries.clone()),
                _ => map.controls[0].long_press = Some(entries.clone()),
            }
            assert!(map.validate().is_err());
        }
    }
    let mut map = keymap();
    map.controls[4].double_press = Some(vec![KeyEntry::new(4)]);
    assert_eq!(map.validate(), Err(Error::UnsupportedGesture));
    map = keymap();
    map.controls[5].long_press_behavior = LongPressBehavior::Tap;
    assert_eq!(map.validate(), Err(Error::UnsupportedGesture));
    map = keymap();
    map.controls[0].double_press_behavior = LongPressBehavior::Hold;
    // After changing fields directly, align the version number first so validation reports the
    // content error rather than a version error.
    assert_eq!(map.validate(), Err(Error::InvalidDoublePressBehavior));
    map = keymap();
    map.controls[0].long_press_tap_count = 21;
    assert_eq!(map.validate(), Err(Error::InvalidLongPressTapCount));
    map = keymap();
    map.controls[4].press_action = Some(HostAction::MomentaryLayer(1));
    assert_eq!(map.validate(), Err(Error::InvalidLayerAction));
}

#[test]
fn toggle_round_trips_on_keys_and_is_rejected_on_rotation() {
    const TOGGLE: LongPressBehavior = LongPressBehavior::Toggle;
    let mut map = keymap();
    for control in map.controls.iter_mut().filter(|c| c.index < 4) {
        control.press_behavior = TOGGLE;
        control.double_press = Some(vec![KeyEntry::new(4)]);
        control.double_press_behavior = TOGGLE;
        control.long_press = Some(vec![KeyEntry::new(5)]);
        control.long_press_behavior = TOGGLE;
    }
    let text = String::from_utf8(map.to_json().unwrap()).unwrap();
    assert!(text.contains(r#""version":6"#) && text.contains(r#""pressBehavior":"toggle""#));
    assert_eq!(HostKeymap::from_json(text.as_bytes()).unwrap(), map);

    for index in [4usize, 5] {
        for slot in 0..3 {
            let mut map = keymap();
            let control = &mut map.controls[index];
            match slot {
                0 => control.press_behavior = TOGGLE,
                1 => control.double_press_behavior = TOGGLE,
                _ => control.long_press_behavior = TOGGLE,
            }
            assert_eq!(map.validate(), Err(Error::ToggleOnRotation));
            // Turns on additional layers are rejected too.
            let mut layered = keymap();
            layered.layers.push(HostLayer {
                id: 1,
                controls: vec![map.controls[index].clone()],
                lighting: None,
            });
            assert_eq!(layered.validate(), Err(Error::ToggleOnRotation));
        }
    }
}

#[test]
fn locking_and_one_shot_layers_fit_any_key_gesture_but_not_rotation() {
    for action in [
        HostAction::ToggleLayer(1),
        HostAction::ToLayer(0),
        HostAction::ToLayer(3),
        HostAction::OneShotLayer(3),
    ] {
        let mut map = keymap();
        map.controls[0].press_action = Some(action.clone());
        map.controls[0].double_press_action = Some(action.clone());
        map.controls[3].long_press_action = Some(action.clone());
        assert!(map.validate().is_ok(), "{action:?}");
        map.controls[5].press_action = Some(action.clone());
        assert_eq!(map.validate(), Err(Error::InvalidLayerAction), "{action:?}");
    }
    for bad in [
        HostAction::ToggleLayer(0),
        HostAction::ToggleLayer(4),
        HostAction::ToLayer(4),
        HostAction::OneShotLayer(0),
    ] {
        let mut map = keymap();
        map.controls[1].press_action = Some(bad.clone());
        assert_eq!(map.validate(), Err(Error::InvalidLayerAction), "{bad:?}");
    }
    let mut map = keymap();
    map.controls[0].press_action = Some(HostAction::ToLayer(0));
    map.controls[1].press_action = Some(HostAction::ToggleLayer(2));
    map.controls[2].press_action = Some(HostAction::OneShotLayer(3));
    let json = String::from_utf8(map.to_json().unwrap()).unwrap();
    for wire in [
        r#""toLayer":{"_0":0}"#,
        r#""toggleLayer":{"_0":2}"#,
        r#""oneShotLayer":{"_0":3}"#,
    ] {
        assert!(json.contains(wire), "{wire} in {json}");
    }
    assert_eq!(HostKeymap::from_json(json.as_bytes()).unwrap(), map);
}

#[test]
fn swift_exported_json_imports_and_round_trips() {
    let json = r#"{
      "version": 6,
      "controls": [
        {"index":0,"press":[{"type":2,"code":1}],"pressAction":{"momentaryLayer":{"_0":1}},"longPress":[{"type":2,"code":41}],
         "pressBehavior":"hold","pressTapCount":2,"doublePressBehavior":"tap","doublePressTapCount":2,
         "longPressBehavior":"burst","longPressTapCount":3,"inheritedGestures":[]},
        {"index":1,"press":[{"type":2,"code":40}],"doublePress":[{"type":2,"code":43}],"inheritedGestures":[]},
        {"index":2,"press":[{"type":2,"code":41}],"pressAction":{"library":{"_0":"123E4567-E89B-12D3-A456-426614174000"}}},
        {"index":3,"press":[{"type":2,"code":70}],"pressBehavior":"burst","pressTapCount":4},
        {"index":4,"press":[{"type":2,"code":79}]},
        {"index":5,"press":[{"type":2,"code":42}]}
      ],
      "layers": [{"id":1,"controls":[{"index":1,"press":[{"type":2,"code":4}],"inheritedGestures":["doublePress"]}]}],
      "actionLibrary": [{"id":"123E4567-E89B-12D3-A456-426614174000","name":"Editor","slot":0,
                         "action":{"macro":{"_0":[{"application":{"_0":{"bundleIdentifier":"com.example.editor","path":"","name":"Editor"}}},{"delay":{"_0":0.2}},{"keyboard":{"_0":[{"type":2,"code":227},{"type":2,"code":4}]}}]}}}],
      "doublePressWindow": 0.3,
      "longPressThreshold": 0.6
    }"#;
    let map = HostKeymap::from_json(json.as_bytes()).unwrap();
    assert_eq!(map.version, 6);
    assert_eq!(
        map.controls[0].effective_press(),
        HostAction::MomentaryLayer(1)
    );
    assert_eq!(map.controls[0].long_press_tap_count, 3);
    assert_eq!(map.controls[3].press_behavior, LongPressBehavior::Burst);
    assert_eq!(map.layers[0].controls[0].inherited_gestures.len(), 1);
    assert_eq!(
        map.resolved_control(1, &[1]).unwrap().press,
        vec![KeyEntry::new(4)]
    );
    assert_eq!(
        map.resolved_control(1, &[1]).unwrap().double_press,
        Some(vec![KeyEntry::new(43)])
    );
    let resolved = map.resolve(&map.controls[2].effective_press()).unwrap();
    assert!(matches!(resolved, HostAction::Macro(ref steps) if steps.len() == 3));
    let bytes = map.to_json().unwrap();
    let again = HostKeymap::from_json(&bytes).unwrap();
    assert_eq!(again, map);
    let text = String::from_utf8(bytes).unwrap();
    assert!(text.contains(r#""momentaryLayer":{"_0":1}"#));
    assert!(text.contains(r#""inheritedGestures":["doublePress"]"#));
    assert!(!text.contains("null"));
}

#[test]
fn tap_counts_are_validated_and_extensions_round_trip() {
    let mut map = keymap();
    assert_eq!(map.version, HostKeymap::VERSION);
    map.controls[0].press_action = Some(HostAction::Application(ApplicationTarget {
        bundle_identifier: "a.b".into(),
        path: String::new(),
        name: "A".into(),
    }));
    map.action_library.push(NamedHostAction {
        id: "123e4567-e89b-12d3-a456-426614174000".into(),
        name: "Macro".into(),
        slot: 0,
        action: HostAction::Macro(vec![MacroStep::Delay(0.5)]),
    });
    map.layers.push(HostLayer {
        id: 2,
        controls: vec![],
        lighting: None,
    });
    map.controls[1].press_tap_count = 3;
    assert!(map.validate().is_ok());
    map.controls[1].press_tap_count = 1;
    assert_eq!(map.validate(), Err(Error::InvalidPressTapCount));
    map.controls[1].press_tap_count = 5;
    assert!(map.validate().is_ok());
    // Only version 6 is accepted.
    let mut stale = map.clone();
    stale.version = 5;
    assert_eq!(stale.validate(), Err(Error::UnsupportedVersion));
    // Pointer movement and mouse page entries round-trip as usual.
    let mut extended = keymap();
    extended.controls[4].press_action = Some(HostAction::PointerMove(lackey_host::PointerDelta {
        dx: 20,
        dy: 0,
    }));
    assert!(extended.validate().is_ok());
    let text = String::from_utf8(extended.to_json().unwrap()).unwrap();
    assert!(
        text.contains(r#""version":6"#)
            && text.contains(r#""pointerMove":{"_0":{"dx":20,"dy":0}}"#)
    );
    assert_eq!(HostKeymap::from_json(text.as_bytes()).unwrap(), extended);
    // Scrolling: the knob sends N notches at once per notch turned; it can also go in a halo
    // option.
    let mut fast = keymap();
    fast.controls[4].press_action = Some(HostAction::Scroll(lackey_host::ScrollDelta {
        dx: 0,
        dy: 5,
    }));
    fast.halos = vec![lackey_host::Halo {
        id: "h".into(),
        name: "h".into(),
        options: vec![lackey_host::HaloOption {
            label: "up".into(),
            action: HostAction::Scroll(lackey_host::ScrollDelta { dx: 0, dy: -5 }),
        }],
    }];
    assert!(fast.validate().is_ok());
    let text = String::from_utf8(fast.to_json().unwrap()).unwrap();
    assert!(text.contains(r#""scroll":{"_0":{"dx":0,"dy":5}}"#));
    assert_eq!(HostKeymap::from_json(text.as_bytes()).unwrap(), fast);
    fast.controls[5].press_action = Some(HostAction::Scroll(lackey_host::ScrollDelta {
        dx: 0,
        dy: 0,
    }));
    assert_eq!(fast.validate(), Err(Error::InvalidScrollDelta));
    let mut wheel = keymap();
    wheel.controls[5].press = vec![KeyEntry::mouse(lackey_proto::MouseCode::WheelUp)];
    assert!(wheel.validate().is_ok());
    let future = r#"{"version":9,"controls":[],"doublePressWindow":0.25,"longPressThreshold":0.5}"#;
    assert_eq!(
        HostKeymap::from_json(future.as_bytes()),
        Err(Error::UnsupportedVersion)
    );
    let future_action = r#"{"version":6,"controls":[{"index":0,"press":[],"pressAction":{"futureAction":{"_0":2}}}],"doublePressWindow":0.25,"longPressThreshold":0.5}"#;
    assert!(matches!(
        HostKeymap::from_json(future_action.as_bytes()),
        Err(Error::Json(_))
    ));
}

/// A real keymap file from a Linux machine in 2026-11 (with a halo, an action library and one
/// layer). Lackey saves in an indented format: the file is 34 KB, but only 8.6 KB of content
/// without the indentation. The 32 KiB limit used to apply to the file size, so it could not be
/// read back after a restart and the app silently switched to the factory keymap on the device.
const PRETTY_34K: &[u8] = include_bytes!("fixtures/keymap-pretty-34k.json");

#[test]
fn size_limit_counts_content_not_indentation() {
    assert!(
        PRETTY_34K.len() > 32 * 1024,
        "the fixture should be larger than 32 KiB"
    );
    let map = HostKeymap::from_json(PRETTY_34K).unwrap();
    assert_eq!(map.halos.len(), 1);
    assert_eq!(map.halos[0].options.len(), 6);
    assert_eq!(map.action_library.len(), 6);
    assert_eq!(map.layers.len(), 1);
    // What is read back matches what is written compactly.
    assert_eq!(HostKeymap::from_json(&map.to_json().unwrap()).unwrap(), map);
}

#[test]
fn profile_size_limit_counts_content_not_indentation() {
    let keymap: serde_json::Value = serde_json::from_slice(PRETTY_34K).unwrap();
    let profile = serde_json::json!({
        "id": "123e4567-e89b-12d3-a456-426614174000",
        "version": 2,
        "name": "Daily",
        "keymap": keymap,
    });
    let pretty = serde_json::to_vec_pretty(&profile).unwrap();
    assert!(pretty.len() > 32 * 1024);
    let profile = HostProfile::from_json(&pretty).unwrap();
    assert_eq!(profile.keymap.halos.len(), 1);
}

#[test]
fn content_over_32_kib_is_still_too_large() {
    // Still over 32 KiB without whitespace: rejected as before (ahead of the version and structure
    // checks).
    let padding = "a".repeat(32 * 1024);
    let compact = format!(r#"{{"version":6,"controls":[],"x":"{padding}"}}"#);
    assert_eq!(
        HostKeymap::from_json(compact.as_bytes()),
        Err(Error::TooLarge)
    );
    let profile = format!(r#"{{"id":"x","version":2,"name":"x","x":"{padding}"}}"#);
    assert_eq!(
        HostProfile::from_json(profile.as_bytes()),
        Err(Error::TooLarge)
    );
}

#[test]
fn huge_file_is_rejected_before_parsing() {
    // The file itself is over 1 MiB: rejected without parsing.
    let huge = vec![b' '; 1024 * 1024 + 1];
    assert_eq!(HostKeymap::from_json(&huge), Err(Error::TooLarge));
    assert_eq!(HostProfile::from_json(&huge), Err(Error::TooLarge));
}

#[test]
fn profile_round_trip_and_legacy_codes_migration() {
    let profile = HostProfile {
        id: "123e4567-e89b-12d3-a456-426614174000".into(),
        name: "Daily".into(),
        keymap: keymap(),
    };
    let bytes = profile.to_json().unwrap();
    assert_eq!(HostProfile::from_json(&bytes).unwrap(), profile);
    let legacy = r#"{"id":"123E4567-E89B-12D3-A456-426614174000","version":1,"name":"Old","codes":[1,40,41,70,79,42]}"#;
    let migrated = HostProfile::from_json(legacy.as_bytes()).unwrap();
    assert_eq!(migrated.keymap.controls[3].press, vec![KeyEntry::new(70)]);
    assert_eq!(migrated.keymap.version, 6);
    let bad = r#"{"id":"123E4567-E89B-12D3-A456-426614174000","version":3,"name":"x"}"#;
    assert_eq!(
        HostProfile::from_json(bad.as_bytes()),
        Err(Error::UnsupportedVersion)
    );
    let blank = HostProfile {
        name: "   ".into(),
        ..profile
    };
    assert_eq!(blank.validate(), Err(Error::InvalidName));
}

#[test]
fn halos_are_validated_and_referenced_by_id() {
    use lackey_host::{Halo, HaloOption};
    let mut map = keymap();
    map.halos.push(Halo {
        id: "apps".into(),
        name: "Apps".into(),
        options: vec![
            HaloOption {
                label: "Editor".into(),
                action: HostAction::Application(ApplicationTarget {
                    bundle_identifier: "gnome-text-editor".into(),
                    path: String::new(),
                    name: "Editor".into(),
                }),
            },
            HaloOption {
                label: "Enter".into(),
                action: HostAction::Keyboard(vec![KeyEntry::new(0x28)]),
            },
        ],
    });
    map.controls[3].press_action = Some(HostAction::Halo("apps".into()));
    assert_eq!(map.version, 6);
    assert!(map.validate().is_ok());
    let bytes = map.to_json().unwrap();
    let text = String::from_utf8(bytes.clone()).unwrap();
    assert!(text.contains(r#""halo":{"_0":"apps"}"#) && text.contains(r#""halos":[{"id":"apps""#));
    assert_eq!(HostKeymap::from_json(&bytes).unwrap(), map);
    assert_eq!(map.halo("apps").map(|h| h.options.len()), Some(2));
    map.controls[3].press_action = Some(HostAction::Halo("nope".into()));
    assert_eq!(map.validate(), Err(Error::MissingHalo));
    map.controls[3].press_action = None;
    map.halos[0].options.clear();
    assert_eq!(map.validate(), Err(Error::InvalidHalo));
    for layer_action in [
        HostAction::MomentaryLayer(1),
        HostAction::ToggleLayer(1),
        HostAction::ToLayer(0),
        HostAction::OneShotLayer(1),
    ] {
        map.halos[0].options = vec![HaloOption {
            label: "x".into(),
            action: layer_action,
        }];
        assert_eq!(map.validate(), Err(Error::InvalidHalo));
    }
    map.halos[0].options = (0..9)
        .map(|i| HaloOption {
            label: format!("{i}"),
            action: HostAction::Keyboard(vec![]),
        })
        .collect();
    assert_eq!(map.validate(), Err(Error::InvalidHalo));
}

#[test]
fn a_layer_held_on_press_beside_a_double_names_the_key_and_the_layer() {
    let mut map = keymap();
    map.controls[0].press_action = Some(HostAction::MomentaryLayer(1));
    map.controls[0].double_press_action = Some(HostAction::ToggleLayer(2));
    let error = map.validate().unwrap_err();
    assert_eq!(
        error,
        Error::HeldLayerWithDouble {
            control: 0,
            layer: 0
        }
    );
    assert!(error.to_string().starts_with("Top key on layer 0:"));
}
