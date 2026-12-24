# Per-layer backlight · Phase 2 implementation plan (model, runtime, UI)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every Layer can have its own effects for the four lights (off / solid / breathe + brightness 0–20), and the device lights change along when MO is held to switch layers; the right side of the Layer bar on the keymap page shows and edits the current layer's backlight, and the light rings on the device render preview it live.

**Architecture:** Backlight records go into the keymap file (`lighting` at the top level and in each `layers[]` entry, optional). Rust `host` is responsible for parsing, validation, the pure function "set of active layers → effective backlight" and the mapping to the device record; when the active layers change, `runtime` writes the effective backlight to the device after a 100 ms debounce (changing only the kind / brightness of the four lights, reusing the existing minimal-difference write sequence), and puts the active layers and the effective backlight into the snapshot and events; the frontend only edits the draft and previews it.

**Tech Stack:** Rust workspace (`halokey-proto` / `halokey-host` / `halokey-runtime` / `apps/halokey`), Svelte 5 + TypeScript + vitest (`ui/`).

**Spec:** `docs/superpowers/specs/2026-10-17-settings-ui-redesign-design.md` §4.1 backlight strip, §4.2 light ring preview, §7 data model, §8 `snapshot.effectiveLighting` and the `layers` event, §10 tests, §12 phase 2.

## Global Constraints

- Config version: `required_version()` is 6 for files with `lighting`; the version is decided by Rust, and the frontend does not change the version number.
- `LightEffect { mode: off|solid|breathe, brightness: 0–20 }`; mapping to the device record: `kind` = 0/1/2, `brightness` is written to both `always_on_brightness` and `breathe_brightness`; `work_time` and `breathe_level` keep the device's current values.
- Runtime rules (§7): when the set of active layers changes, take the highest-numbered active layer that has a backlight, otherwise Layer 0; compare with the last effective backlight written and write to the device only if it differs; writes go through a 100 ms debounce; when no layer has a backlight, do not touch the lights.
- The lighting mode / all-on brightness are not in the keymap file; the runtime changes only `kind` and the two brightness fields of the four lights and does not touch `mode` / `brightness`.
- The order of the four lights is fixed: key 1, key 2, key 3, knob (consistent with `proto::Lighting.lights`).
- Interface text uses Chinese as the source and always goes through `t()`, with the English table kept in sync; `npm test`, `npm run check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and `python3 tools/check_docs.py` are all green at the end of every task; commits are in English, ending with `Co-Authored-By: Claude Fable 5.1 <noreply@anthropic.com>`.
- Add no dependencies.
- The debug build loads the Vite dev server (`cd ui && npm run dev`); the release build `cargo build --release -p halokey-app` automatically recompiles and embeds `ui/dist` (run `npm run build` first).

## Review Focus

1. **An old file without `lighting`**: opening, saving and running must all behave exactly as in phase 1, and the device lights must not be rewritten even once. → Task 1 round-trip test (no field → still no field after serialization), Task 3 scheduler test (no backlight → never writes).
2. **The lights do not return to Layer 0 after MO is held and released** (or a quick press and release writes only once): on release the set of active layers is empty → the effective backlight returns to Layer 0 → it is written back after 100 ms. → Task 3 scheduler tests "press → release → one write back" and "press → quick release → collapsed" with a fake clock.
3. **A device write fails (the key unit is asleep, the read-back does not match)**: record a single error, no retry storm; try again at the next active layer change. → Task 4's handling of the failure branch: `fail()` once and clear pending, with `last_written` set to `None`.
4. **Toggling Layer 1's "Follow Layer 0" switch back and forth**: turning it off creates the record (copying the current effective backlight), turning it on deletes the record; toggling back and forth leaves no junk fields. → Task 6 reducer test.
5. **A file with out-of-range brightness / the wrong number of lights**: Rust validation rejects it with a readable error, and the frontend shows red text in the bottom bar when saving. → Task 1 validation tests + Task 8 mock validation.

---

## File structure

```
crates/host/src/lighting.rs        LightEffect / LayerLighting: types, serde, validation, mapping to proto::Lighting
crates/host/src/keymap.rs          HostKeymap.lighting / HostLayer.lighting, Wire, required_version, validate, effective_lighting()
crates/host/tests/lighting.rs      pure function tests
crates/runtime/src/lighting.rs     LightingScheduler: debounce + deduplication (testable with a fake clock)
crates/runtime/src/lib.rs          Snapshot.effective_lighting, Event::Layers, scheduler wiring, device writes
apps/halokey/src/main.rs           UiSnapshot.effective_lighting, UiEvent::Layers
ui/src/model/keymap.ts             LightEffect / LayerLighting types
ui/src/model/draft.ts              effectiveLighting / setLightEffect / setFollowBase / clearBaseLighting
ui/src/lib/tauri.ts                UiSnapshot.effectiveLighting, UiEvent layers
ui/src/components/BacklightStrip.svelte   status strip on the right of the Layer bar + expandable editor
ui/src/components/LayerBar.svelte  pass in the right slot (already exists)
ui/src/pages/Keymap.svelte         wire up the backlight strip; the light rings on the render take the effective backlight
ui/src/lib/i18n.ts                 new strings
docs/03-config-format.md (+zh)     lighting field
docs/examples/layer-backlight.json example: Layer 0 solid, Layer 1 breathe, key 1 = MO(1)
```

---

### Task 1: Model — `LightEffect` / `LayerLighting`, keymap file fields, validation, version

**Files:**
- Create: `crates/host/src/lighting.rs`
- Modify: `crates/host/src/keymap.rs` (`HostKeymap`, `HostLayer`, `Wire`, `required_version`, `validate`, `new`), `crates/host/src/lib.rs`
- Test: `crates/host/tests/lighting.rs`

**Interfaces:**
- Produces (exported by `halokey_host`):
  - `pub enum LightMode { Off, Solid, Breathe }` (serde `rename_all = "lowercase"`)
  - `pub struct LightEffect { pub mode: LightMode, pub brightness: u8 }`
  - `pub struct LayerLighting { pub lights: [LightEffect; 4] }`; `LayerLighting::validate(&self) -> Result<(), Error>` (brightness ≤ 20); `LayerLighting::device_lighting(&self, current: &halokey_proto::Lighting) -> halokey_proto::Lighting`
  - `HostKeymap.lighting: Option<LayerLighting>`, `HostLayer.lighting: Option<LayerLighting>`
  - `HostKeymap::effective_lighting(&self, active: &[u8]) -> Option<&LayerLighting>`
  - `Error::InvalidLighting` (Display: "Backlight brightness must be between 0 and 20.")

- [ ] **Step 1: Write the failing tests**

`crates/host/tests/lighting.rs`:

```rust
//! Per-layer backlight: field round trip, version, validation, effective backlight resolution, mapping to the device record.
use halokey_host::{Error, HostAction, HostKeymap, HostLayer, LayerLighting, LightEffect, LightMode};
use halokey_proto::{IndicatorLight, Lighting};

fn effects(mode: LightMode, brightness: u8) -> LayerLighting {
    LayerLighting { lights: [LightEffect { mode, brightness }; 4] }
}

#[test]
fn files_without_lighting_round_trip_unchanged() {
    let map = HostKeymap::default_keymap();
    let json = String::from_utf8(map.to_json().unwrap()).unwrap();
    assert!(!json.contains("lighting"));
    let back = HostKeymap::from_json(json.as_bytes()).unwrap();
    assert_eq!(back.lighting, None);
    assert_eq!(back.version, 1);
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
    map.normalize_version();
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
    map.normalize_version();
    assert!(matches!(map.validate(), Err(Error::InvalidLighting)));
    let json = br#"{"version":6,"controls":[],"lighting":{"lights":[{"mode":"solid","brightness":3}]},"doublePressWindow":0.25,"longPressThreshold":0.5}"#;
    assert!(HostKeymap::from_json(json).is_err(), "a record with three lights must be rejected");
}

#[test]
fn effective_lighting_picks_highest_active_layer_with_a_record() {
    let mut map = HostKeymap::default_keymap();
    map.controls[0].press_action = Some(HostAction::MomentaryLayer(1));
    map.controls[1].press_action = Some(HostAction::MomentaryLayer(3));
    map.layers.push(HostLayer { id: 1, controls: Vec::new(), lighting: Some(effects(LightMode::Breathe, 5)) });
    map.layers.push(HostLayer { id: 3, controls: Vec::new(), lighting: None });
    assert_eq!(map.effective_lighting(&[]), None, "Layer 0 has no record → leave the lights alone");
    assert_eq!(map.effective_lighting(&[3]), None, "Layer 3 has no record and Layer 0 has no record");
    assert_eq!(map.effective_lighting(&[1, 3]).unwrap().lights[0].brightness, 5);
    map.lighting = Some(effects(LightMode::Solid, 9));
    assert_eq!(map.effective_lighting(&[3]).unwrap().lights[0].brightness, 9, "Layer 3 has no record → back to Layer 0");
    assert_eq!(map.effective_lighting(&[1]).unwrap().lights[0].brightness, 5);
}

#[test]
fn device_mapping_keeps_work_time_and_breathe_level() {
    let current = Lighting {
        mode: 2,
        brightness: 14,
        lights: [IndicatorLight { kind: 1, work_time: 7, breathe_level: 3, breathe_brightness: 1, always_on_brightness: 2 }; 4],
    };
    let mut want = effects(LightMode::Breathe, 20);
    want.lights[3] = LightEffect { mode: LightMode::Off, brightness: 0 };
    let out = want.device_lighting(&current);
    assert_eq!(out.mode, 2);
    assert_eq!(out.brightness, 14);
    assert_eq!(out.lights[0], IndicatorLight { kind: 2, work_time: 7, breathe_level: 3, breathe_brightness: 20, always_on_brightness: 20 });
    assert_eq!(out.lights[3].kind, 0);
    assert_eq!(out.lights[3].always_on_brightness, 0);
}
```

- [ ] **Step 2: Run and confirm they fail**

Run: `cd ~/Desktop/halokey && source ~/.cargo/env && cargo test -p halokey-host --test lighting 2>&1 | grep -E "^error|cannot find" | head -3`
Expected: compile error, `LayerLighting` / `LightEffect` / `LightMode` do not exist.

- [ ] **Step 3: Implement `crates/host/src/lighting.rs`**

```rust
//! Per-layer backlight: the effects of the four lights on each layer, and the mapping to the device's indicator light records.

use halokey_proto::{IndicatorLight, Lighting};
use serde::{Deserialize, Serialize};

use crate::Error;

/// Light effect, corresponding to the device `kind` 0 / 1 / 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LightMode {
    Off,
    Solid,
    Breathe,
}

impl LightMode {
    pub const fn kind(self) -> u8 {
        match self {
            LightMode::Off => 0,
            LightMode::Solid => 1,
            LightMode::Breathe => 2,
        }
    }
}

/// One light: effect + brightness 0–20.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightEffect {
    pub mode: LightMode,
    pub brightness: u8,
}

/// The four lights of a layer: key 1, key 2, key 3, knob.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayerLighting {
    pub lights: [LightEffect; 4],
}

impl LayerLighting {
    pub const MAX_BRIGHTNESS: u8 = 20;

    pub fn validate(&self) -> Result<(), Error> {
        if self.lights.iter().any(|l| l.brightness > Self::MAX_BRIGHTNESS) {
            return Err(Error::InvalidLighting);
        }
        Ok(())
    }

    /// Apply to the device's current record: change only `kind` and the two brightness fields; mode / all-on brightness / work duration / breathe parameters keep their current values.
    pub fn device_lighting(&self, current: &Lighting) -> Lighting {
        let mut out = current.clone();
        for (slot, effect) in out.lights.iter_mut().zip(self.lights.iter()) {
            *slot = IndicatorLight {
                kind: effect.mode.kind(),
                work_time: slot.work_time,
                breathe_level: slot.breathe_level,
                breathe_brightness: effect.brightness,
                always_on_brightness: effect.brightness,
            };
        }
        out
    }
}
```

`crates/host/src/error.rs`: add the variant `InvalidLighting` after `InvalidPressTapCount`, and add `Error::InvalidLighting => f.write_str("Backlight brightness must be between 0 and 20."),` to `Display`. `crates/host/src/lib.rs`: `pub mod lighting;` and `pub use lighting::{LayerLighting, LightEffect, LightMode};`.

- [ ] **Step 4: Wire into `keymap.rs`**

- Add a field to `HostLayer`: `#[serde(default, skip_serializing_if = "Option::is_none")] pub lighting: Option<LayerLighting>,` (`HostLayer` derives serde directly, so the field attributes go on the struct). Add `lighting: None` to the three existing `HostLayer { id, controls }` literals: `crates/host/tests/gesture.rs:332`, `:350`, `crates/host/tests/keymap_json.rs:196`.
- Add the field `pub lighting: Option<LayerLighting>` to `HostKeymap`; `lighting: None` in `new()`; add `#[serde(default, skip_serializing_if = "Option::is_none")] lighting: Option<LayerLighting>` to `Wire` and carry it over in both `From<HostKeymap> for Wire` and `from_value`.
- At the start of `required_version()` add:

```rust
        if self.lighting.is_some() || self.layers.iter().any(|l| l.lighting.is_some()) {
            return 6;
        }
```

- In `validate()`, before the control loop, add:

```rust
        if let Some(l) = &self.lighting {
            l.validate()?;
        }
        for layer in &self.layers {
            if let Some(l) = &layer.lighting {
                l.validate()?;
            }
        }
```

  `LayerLighting.lights` is a fixed-length array, so JSON with three lights already fails during serde deserialization (`Error::Json`); `is_err()` is enough in the test.
- New method:

```rust
    /// Set of active layers (bottom to top) → effective backlight: the highest-numbered active layer with a record, otherwise Layer 0's record.
    pub fn effective_lighting(&self, active: &[u8]) -> Option<&LayerLighting> {
        active
            .iter()
            .rev()
            .find_map(|id| self.layers.iter().find(|l| l.id == *id).and_then(|l| l.lighting.as_ref()))
            .or(self.lighting.as_ref())
    }
```

- [ ] **Step 5: Run the tests**

Run: `cargo test -p halokey-host 2>&1 | grep -E "test result|FAILED|panicked"`
Expected: all `ok` (including the 6 cases in the new file). Then run `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` to confirm that every `HostLayer {` construction in the other crates has been completed.

- [ ] **Step 6: Commit**

```bash
git add crates/host && git commit -m "feat(host): per-layer backlight model with validation, version 6 and effective-lighting lookup

Co-Authored-By: Claude Fable 5.1 <noreply@anthropic.com>"
```

---

### Task 2: Example and documentation

**Files:**
- Create: `docs/examples/layer-backlight.json`
- Modify: `docs/03-config-format.md`, `docs/03-config-format.zh.md`
- Test: `crates/host/tests/lighting.rs` (add a case that reads the example)

**Interfaces:** No new interfaces; the example is referenced by the frontend round-trip test in Task 6.

- [ ] **Step 1: Write the failing test (append to `crates/host/tests/lighting.rs`)**

```rust
#[test]
fn example_layer_backlight_parses() {
    let bytes = include_bytes!("../../../docs/examples/layer-backlight.json");
    let map = HostKeymap::from_json(bytes).unwrap();
    assert_eq!(map.version, 6);
    assert_eq!(map.effective_lighting(&[1]).unwrap().lights[0].mode, LightMode::Breathe);
    assert_eq!(map.effective_lighting(&[]).unwrap().lights[0].mode, LightMode::Solid);
}
```

Run: `cargo test -p halokey-host --test lighting example 2>&1 | grep -E "error|panicked|test result" | head -3` → compile error (the file does not exist).

- [ ] **Step 2: Write the example `docs/examples/layer-backlight.json`**

```json
{
  "version": 6,
  "controls": [
    { "index": 0, "press": [{ "type": 2, "code": 0 }], "pressAction": { "momentaryLayer": { "_0": 1 } } },
    { "index": 1, "press": [{ "type": 2, "code": 40 }] },
    { "index": 2, "press": [{ "type": 2, "code": 41 }] },
    { "index": 3, "press": [{ "type": 2, "code": 70 }] },
    { "index": 4, "press": [{ "type": 7, "code": 6 }] },
    { "index": 5, "press": [{ "type": 7, "code": 5 }] }
  ],
  "lighting": {
    "lights": [
      { "mode": "solid", "brightness": 10 },
      { "mode": "solid", "brightness": 10 },
      { "mode": "solid", "brightness": 10 },
      { "mode": "off", "brightness": 0 }
    ]
  },
  "layers": [
    {
      "id": 1,
      "controls": [
        { "index": 1, "press": [{ "type": 2, "code": 43 }], "inheritedGestures": ["doublePress", "longPress"] }
      ],
      "lighting": {
        "lights": [
          { "mode": "breathe", "brightness": 20 },
          { "mode": "breathe", "brightness": 20 },
          { "mode": "breathe", "brightness": 20 },
          { "mode": "solid", "brightness": 20 }
        ]
      }
    }
  ],
  "doublePressWindow": 0.25,
  "longPressThreshold": 0.5
}
```

Meaning: hold key 1 to enter Layer 1, key 2 becomes Tab, the three keys breathe and the knob is solid; on release, back to Layer 0 with the three keys solid at 10 and the knob off.

- [ ] **Step 3: Documentation**

Add a row to the table in `docs/03-config-format.md` §1:

```markdown
| `lighting` | Optional per-layer backlight: `{ "lights": [ { "mode": "off|solid|breathe", "brightness": 0–20 } ×4 ] }` in the order key 1, key 2, key 3, knob. Also allowed inside each `layers[]` entry. The runtime writes the highest active layer's record (falling back to the top level) to the device's four indicator lights, keeping `work_time` / `breathe_level` and the global mode / brightness untouched. Omitted everywhere = never touch the lights. Requires version 6. |
```

Add a line to §5 Examples pointing to `docs/examples/layer-backlight.json` ("hold key 1 to breathe all keys"). The Chinese version `docs/03-config-format.zh.md` has the same structure in the same place:

```markdown
| `lighting` | 可选的分层背光：`{ "lights": [ { "mode": "off|solid|breathe", "brightness": 0–20 } ×4 ] }`，顺序为键 1、键 2、键 3、旋钮。`layers[]` 里的每一层也可以带。运行时把编号最高的活动层的记录（没有则用顶层的）写进设备四盏指示灯，`work_time` / `breathe_level` 与全局模式 / 亮度保持不动。全部缺省 = 从不碰灯。需要版本 6。 |
```

- [ ] **Step 4: Verify**

Run: `cargo test -p halokey-host 2>&1 | grep "test result" && python3 tools/check_docs.py | tail -1`
Expected: all ok; `✅ All checks passed`.

- [ ] **Step 5: Commit**

```bash
git add docs crates/host/tests && git commit -m "docs: document the lighting field and add a layer-backlight example

Co-Authored-By: Claude Fable 5.1 <noreply@anthropic.com>"
```

---

### Task 3: Runtime scheduler (debounce + deduplication, pure logic)

**Files:**
- Create: `crates/runtime/src/lighting.rs`
- Modify: `crates/runtime/src/lib.rs` (`mod lighting;`)
- Test: `#[cfg(test)] mod tests` inside `crates/runtime/src/lighting.rs`

**Interfaces:**
- Produces: `pub(crate) struct LightingScheduler`;
  - `LightingScheduler::new() -> Self`
  - `fn note(&mut self, desired: Option<LayerLighting>, now: Instant)`: record "what it should be now" and reset the debounce timer
  - `fn due(&mut self, now: Instant) -> Option<LayerLighting>`: when the debounce has expired and the value differs from the last successful write, return the value to write (returning it counts as "being written"; the caller then calls `written` or `failed`)
  - `fn written(&mut self, value: LayerLighting)`, `fn failed(&mut self)`
  - `pub(crate) const DEBOUNCE: Duration = Duration::from_millis(100)`

- [ ] **Step 1: Write the failing tests**

```rust
//! Per-layer backlight write scheduling: 100 ms debounce, write to the device only when the effective backlight changes.
use std::time::{Duration, Instant};

use halokey_host::LayerLighting;

pub(crate) const DEBOUNCE: Duration = Duration::from_millis(100);

#[cfg(test)]
mod tests {
    use super::*;
    use halokey_host::{LightEffect, LightMode};

    fn l(b: u8) -> LayerLighting {
        LayerLighting { lights: [LightEffect { mode: LightMode::Solid, brightness: b }; 4] }
    }

    #[test]
    fn nothing_is_written_without_a_record() {
        let t0 = Instant::now();
        let mut s = LightingScheduler::new();
        s.note(None, t0);
        assert_eq!(s.due(t0 + Duration::from_secs(1)), None);
    }

    #[test]
    fn writes_once_after_debounce_and_not_again_for_the_same_value() {
        let t0 = Instant::now();
        let mut s = LightingScheduler::new();
        s.note(Some(l(5)), t0);
        assert_eq!(s.due(t0 + Duration::from_millis(50)), None, "debounce not reached yet");
        assert_eq!(s.due(t0 + DEBOUNCE), Some(l(5)));
        s.written(l(5));
        s.note(Some(l(5)), t0 + Duration::from_millis(300));
        assert_eq!(s.due(t0 + Duration::from_millis(500)), None, "value unchanged, no rewrite");
    }

    #[test]
    fn press_and_quick_release_collapse_into_one_write() {
        let t0 = Instant::now();
        let mut s = LightingScheduler::new();
        s.note(Some(l(1)), t0);
        s.written(l(1));
        s.note(Some(l(2)), t0 + Duration::from_millis(10)); // press MO
        s.note(Some(l(1)), t0 + Duration::from_millis(40)); // release soon after
        assert_eq!(s.due(t0 + Duration::from_millis(200)), None, "back to the original value, no write needed at all");
    }

    #[test]
    fn release_writes_layer0_back() {
        let t0 = Instant::now();
        let mut s = LightingScheduler::new();
        s.note(Some(l(1)), t0);
        assert_eq!(s.due(t0 + DEBOUNCE), Some(l(1)));
        s.written(l(1));
        s.note(Some(l(2)), t0 + Duration::from_secs(1));
        assert_eq!(s.due(t0 + Duration::from_secs(1) + DEBOUNCE), Some(l(2)));
        s.written(l(2));
        s.note(Some(l(1)), t0 + Duration::from_secs(2));
        assert_eq!(s.due(t0 + Duration::from_secs(2) + DEBOUNCE), Some(l(1)));
    }

    #[test]
    fn failure_forgets_last_written_so_the_next_change_retries() {
        let t0 = Instant::now();
        let mut s = LightingScheduler::new();
        s.note(Some(l(3)), t0);
        assert_eq!(s.due(t0 + DEBOUNCE), Some(l(3)));
        s.failed();
        assert_eq!(s.due(t0 + Duration::from_secs(1)), None, "no automatic retry storm after a failure");
        s.note(Some(l(3)), t0 + Duration::from_secs(2));
        assert_eq!(s.due(t0 + Duration::from_secs(2) + DEBOUNCE), Some(l(3)), "try again at the next change");
    }
}
```

Run: `cargo test -p halokey-runtime lighting 2>&1 | grep -E "^error|cannot find|test result" | head -3` (first add `mod lighting;` to `lib.rs`)
Expected: compile error, `LightingScheduler` does not exist.

- [ ] **Step 2: Implement (above the test module in the same file)**

```rust
/// Turns "the active layers changed" into "what to write and when to write it".
pub(crate) struct LightingScheduler {
    /// The effective backlight that should apply now; `None` = leave the lights alone.
    desired: Option<LayerLighting>,
    /// Time of the most recent `note`; the debounce counts from here.
    changed_at: Option<Instant>,
    /// Value of the most recent successful write; cleared after a failure.
    last_written: Option<LayerLighting>,
}

impl LightingScheduler {
    pub(crate) fn new() -> Self {
        LightingScheduler { desired: None, changed_at: None, last_written: None }
    }

    pub(crate) fn note(&mut self, desired: Option<LayerLighting>, now: Instant) {
        if desired != self.desired {
            self.desired = desired;
            self.changed_at = Some(now);
        }
    }

    pub(crate) fn due(&mut self, now: Instant) -> Option<LayerLighting> {
        let changed_at = self.changed_at?;
        if now.duration_since(changed_at) < DEBOUNCE {
            return None;
        }
        self.changed_at = None;
        let desired = self.desired?;
        if Some(desired) == self.last_written {
            return None;
        }
        Some(desired)
    }

    pub(crate) fn written(&mut self, value: LayerLighting) {
        self.last_written = Some(value);
    }

    pub(crate) fn failed(&mut self) {
        self.last_written = None;
    }
}
```

Note the `press_and_quick_release` case: after two `note` calls, `desired` is back to `l(1)` and `changed_at` has been reset, and at `due` it equals `last_written` → `None`. `LayerLighting` needs `Copy` (already derived in Task 1).

- [ ] **Step 3: Run the tests** → `cargo test -p halokey-runtime lighting` 5 cases ok; clippy green.
- [ ] **Step 4: Commit** `git add crates/runtime && git commit -m "feat(runtime): debounced, deduplicated backlight scheduler"` (with Co-Authored-By).

---

### Task 4: Runtime wiring — active layers → device writes, snapshot and events

**Files:**
- Modify: `crates/runtime/src/lib.rs`, `apps/halokey/src/main.rs`
- Test: no new tests in `apps/halokey`; the behavior is covered by the Task 3 unit tests + the hardware checklist (see the Ruling note).

**Interfaces:**
- Produces: `Snapshot.effective_lighting: Option<LayerLighting>`; `Event::Layers(Vec<u8>)` (emitted when the active layers change, with the current set); `UiSnapshot.effectiveLighting: UiLayerLighting | null` (`{ lights: [{ mode: "off"|"solid"|"breathe", brightness }×4] }`, serde `LayerLighting` directly); `UiEvent::Layers { active: Vec<u8> }` (frontend `kind: "layers"`).

- [ ] **Step 1: `Snapshot` and `Event`**

Add `pub effective_lighting: Option<LayerLighting>,` to `Snapshot`; add the variant `/// The set of active layers changed (bottom to top).\n    Layers(Vec<u8>),` to `Event`. Add the field `lighting: LightingScheduler,` to `Worker` (`lighting: LightingScheduler::new()` in `new()`).

- [ ] **Step 2: Feed the scheduler where the active layers change**

Change the existing code in `apply()`

```rust
        let layers = self.router.active_layers();
        self.update(|s| s.active_layers = layers);
```

into a method, and call it in two places, `apply()` and `set_keymap()` (after the configuration is replaced):

```rust
    /// Refresh the set of active layers: snapshot, event, backlight scheduling.
    fn refresh_layers(&mut self) {
        let layers = self.router.active_layers();
        let changed = self.snapshot().active_layers != layers;
        let desired = self
            .snapshot()
            .keymap
            .as_ref()
            .and_then(|m| m.effective_lighting(&layers).copied());
        self.lighting.note(desired, Instant::now());
        self.update(|s| {
            s.active_layers = layers.clone();
            s.effective_lighting = desired;
        });
        if changed {
            (self.on_event)(Event::Layers(layers));
        }
    }
```

In `set_keymap()`, call `self.refresh_layers()` after `self.update(|s| s.keymap = Some(map))` (so that the Layer 0 backlight of the new configuration is written 100 ms later).

- [ ] **Step 3: Write to the device in the connection loop**

After `self.pump_runner(now);` in the connection loop, add:

```rust
            if !self.paused {
                if let Some(desired) = self.lighting.due(Instant::now()) {
                    match write_layer_lighting(transport, &desired) {
                        Ok(()) => self.lighting.written(desired),
                        Err(e) => {
                            self.lighting.failed();
                            self.fail(format!("Backlight write failed: {e}"));
                        }
                    }
                    self.drain_stray();
                }
            }
```

Helper function (placed next to `set_lighting`; reads the current values once, writes only the lights that differ, and does no read-back verification, to save two round trips):

```rust
/// Apply a layer's backlight on top of the device's current values and write it: change only the kind and brightness of the four lights, waiting for the acknowledgement of each write.
fn write_layer_lighting(transport: &mut Transport, desired: &LayerLighting) -> Result<(), String> {
    let current = read_lighting(transport)?;
    let target = desired.device_lighting(&current);
    let writes = settings::lighting_writes(&target, &current).map_err(|e| e.to_string())?;
    for request in &writes {
        transport
            .transact(request, REPLY_TIMEOUT, |f| settings::matches_lighting_write_reply(f, request))
            .map_err(|e| format!("Indicator light write not acknowledged: {e}"))?;
    }
    Ok(())
}
```

Do not write while paused (control handed back); after resuming, write at the next layer change. After a disconnect and reconnect `last_written` should be cleared: at the start of the connection loop (near where the `Connected` event is emitted) add `self.lighting.failed();`, and `self.refresh_layers();` so that the Layer 0 backlight is written once more after reconnecting.

- [ ] **Step 4: Forwarding in the app layer**

`apps/halokey/src/main.rs`: add `effective_lighting: Option<halokey_host::LayerLighting>` to `UiSnapshot` (the serde derive already has camelCase → `effectiveLighting`) and carry it over in `from()`; add `Layers { active: Vec<u8> }` to `UiEvent`, and `Event::Layers(active) => UiEvent::Layers { active }` in `forward()`.

- [ ] **Step 5: Verify**

Run: `cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace 2>&1 | grep -E "FAILED|panicked"; cargo build --release -p halokey-app`
Expected: no clippy warnings, no test failures, the build succeeds.

Quick hardware test (this machine, device online): copy `docs/examples/layer-backlight.json` to `~/.config/halokey/keymap.json` and restart the release build: the three keys should turn solid at 10 and the knob off; hold key 1 → the three keys breathe and the knob is solid; release → back to solid. With `HALOKEY_DEBUG=1`, "Backlight write failed" should not appear on stderr. Record the result in the commit message.

- [ ] **Step 6: Commit** `git add -A && git commit -m "feat(runtime,app): write the active layer's backlight to the device; expose effective lighting and a layers event"` (with Co-Authored-By).

---

### Task 5: Frontend types and bridge

**Files:**
- Modify: `ui/src/model/keymap.ts`, `ui/src/lib/tauri.ts`
- Test: `ui/src/model/__tests__/keymap.test.ts` (add the example to the round trip), `ui/src/lib/__tests__/tauri.test.ts`

**Interfaces:**
- Produces: `type LightMode = "off" | "solid" | "breathe"`, `type LightEffect = { mode: LightMode; brightness: number }`, `type LayerLighting = { lights: LightEffect[] }`; `HostKeymap.lighting?: LayerLighting | null`, `HostLayer.lighting?: LayerLighting | null`; `UiSnapshot.effectiveLighting: LayerLighting | null`; `UiEvent` gains `{ kind: "layers"; active: number[] }`; `LIGHT_NAMES = ["键 1", "键 2", "键 3", "旋钮"] as const` (in `labels.ts`, displayed through `t()`).

- [ ] **Step 1: Write the failing tests**

Add `"layer-backlight.json"` to the file list of the round-trip case in `keymap.test.ts`, and add:

```ts
  it("exposes lighting records", () => {
    const map = example("layer-backlight.json");
    expect(map.lighting?.lights).toHaveLength(4);
    expect(map.layers?.[0]?.lighting?.lights[0]?.mode).toBe("breathe");
  });
```

Add to `tauri.test.ts`:

```ts
  it("mock snapshot carries effectiveLighting", async () => {
    const snap = await api.snapshot();
    expect("effectiveLighting" in snap).toBe(true);
  });
```

Run: `cd ui && npx vitest run src/model/__tests__/keymap.test.ts src/lib/__tests__/tauri.test.ts 2>&1 | grep -E "×|Tests "` → 2 failures (at the type level `npm run check` also reports errors).

- [ ] **Step 2: Implement**

Add the types to `keymap.ts`, and `lighting?: LayerLighting | null` to `HostLayer` / `HostKeymap`. Add `export const LIGHT_NAMES = ["键 1", "键 2", "键 3", "旋钮"] as const;` to `labels.ts`. `tauri.ts`: add `effectiveLighting: LayerLighting | null` to `UiSnapshot` (`effectiveLighting: null` in the mock), and `| { kind: "layers"; active: number[] }` to `UiEvent`.

- [ ] **Step 3: Run** `npm test && npm run check`, all green.
- [ ] **Step 4: Commit** `git add ui && git commit -m "feat(ui): lighting types in the keymap model and bridge"` (with Co-Authored-By).

---

### Task 6: Draft reducer — backlight editing

**Files:**
- Modify: `ui/src/model/draft.ts`
- Test: `ui/src/model/__tests__/draft.test.ts`

**Interfaces:**
- Produces:
  - `effectiveLighting(map: HostKeymap, layer: number): LayerLighting | null` (the layer's record, otherwise Layer 0's record, otherwise `null`)
  - `hasOwnLighting(map, layer): boolean`
  - `setLightEffect(d: Draft, light: number, patch: Partial<LightEffect>): Draft` (writes the currently selected layer; if the layer has no record, first create one from the "current effective backlight" or all off)
  - `setFollowBase(d: Draft, follow: boolean): Draft` (non-base layers: `true` deletes the layer's record, `false` creates a record from the effective backlight; no-op on the base layer)
  - `clearBaseLighting(d: Draft): Draft` (base layer: deleting the record = leave the lights alone; no-op on non-base layers)
  - `DEFAULT_LIGHTING: LayerLighting` (all four `off` / 0)

- [ ] **Step 1: Write the failing tests (append to `draft.test.ts`)**

```ts
import { effectiveLighting, hasOwnLighting, setLightEffect, setFollowBase, clearBaseLighting } from "../draft";
// … (goes into the imports at the top of the file)

describe("draft lighting", () => {
  const loadLit = (): HostKeymap => JSON.parse(readFileSync(resolve(__dirname, "../../../../docs/examples/layer-backlight.json"), "utf8"));
  it("resolves effective lighting per layer", () => {
    const m = loadLit();
    expect(effectiveLighting(m, 0)!.lights[0]!.mode).toBe("solid");
    expect(effectiveLighting(m, 1)!.lights[0]!.mode).toBe("breathe");
    expect(effectiveLighting(m, 2)!.lights[0]!.mode).toBe("solid");
    expect(hasOwnLighting(m, 2)).toBe(false);
    expect(effectiveLighting(load(), 0)).toBeNull();
  });
  it("edits create a record for the selected layer and mark dirty", () => {
    let d = loadSaved(initialDraft(), loadLit());
    d = setLightEffect(select(d, { layer: 2, index: 0, gesture: "press" }), 3, { mode: "breathe", brightness: 7 });
    expect(d.dirty).toBe(true);
    const l2 = d.map!.layers!.find((l) => l.id === 2)!;
    expect(l2.lighting!.lights[3]).toEqual({ mode: "breathe", brightness: 7 });
    expect(l2.lighting!.lights[0]).toEqual({ mode: "solid", brightness: 10 }); // the other lights are copied from the effective backlight
    expect(l2.controls).toEqual([]);
  });
  it("follow toggles create and delete the record cleanly", () => {
    let d = loadSaved(initialDraft(), loadLit());
    d = select(d, { layer: 1, index: 0, gesture: "press" });
    d = setFollowBase(d, true);
    expect(d.map!.layers!.find((l) => l.id === 1)!.lighting).toBeUndefined();
    d = setFollowBase(d, false);
    expect(d.map!.layers!.find((l) => l.id === 1)!.lighting!.lights[0]).toEqual({ mode: "solid", brightness: 10 });
    const before = JSON.stringify(d.map);
    d = setFollowBase(select(d, { layer: 0, index: 0, gesture: "press" }), true);
    expect(JSON.stringify(d.map)).toBe(before);
  });
  it("base layer can drop its record and edits start from all-off when nothing exists", () => {
    let d = loadSaved(initialDraft(), loadLit());
    d = clearBaseLighting(select(d, { layer: 0, index: 0, gesture: "press" }));
    expect(d.map!.lighting).toBeUndefined();
    d = setLightEffect(d, 0, { brightness: 12 });
    expect(d.map!.lighting!.lights[0]).toEqual({ mode: "off", brightness: 12 });
    expect(d.map!.lighting!.lights[1]).toEqual({ mode: "off", brightness: 0 });
  });
  it("clamps brightness to 0–20", () => {
    let d = loadSaved(initialDraft(), loadLit());
    d = setLightEffect(d, 0, { brightness: 99 });
    expect(d.map!.lighting!.lights[0]!.brightness).toBe(20);
    d = setLightEffect(d, 0, { brightness: -4 });
    expect(d.map!.lighting!.lights[0]!.brightness).toBe(0);
  });
});
```

Run: `npx vitest run src/model/__tests__/draft.test.ts` → fails (the functions do not exist).

- [ ] **Step 2: Implement (append to `draft.ts`)**

```ts
import type { LayerLighting, LightEffect } from "./keymap";

export const DEFAULT_LIGHTING: LayerLighting = { lights: Array.from({ length: 4 }, () => ({ mode: "off" as const, brightness: 0 })) };

export function effectiveLighting(map: HostKeymap, layer: number): LayerLighting | null {
  const own = layer === 0 ? map.lighting : map.layers?.find((l) => l.id === layer)?.lighting;
  return own ?? map.lighting ?? null;
}
export const hasOwnLighting = (map: HostKeymap, layer: number): boolean =>
  !!(layer === 0 ? map.lighting : map.layers?.find((l) => l.id === layer)?.lighting);

/** Change one light of the current layer; if the layer has no record, first create one from the effective backlight (or all off). */
export function setLightEffect(d: Draft, light: number, patch: Partial<LightEffect>): Draft {
  if (!d.map || light < 0 || light > 3) return d;
  const map = clone(d.map);
  const layer = d.selection.layer;
  const record: LayerLighting = clone(effectiveLighting(map, layer) ?? DEFAULT_LIGHTING);
  const cur = record.lights[light]!;
  record.lights[light] = { mode: patch.mode ?? cur.mode, brightness: Math.min(20, Math.max(0, Math.round(patch.brightness ?? cur.brightness))) };
  writeLighting(map, layer, record);
  return { ...d, map, dirty: true };
}

/** Non-base layers: following Layer 0 = delete the layer's record; not following = create one from the effective backlight. */
export function setFollowBase(d: Draft, follow: boolean): Draft {
  if (!d.map || d.selection.layer === 0) return d;
  const map = clone(d.map);
  const layer = d.selection.layer;
  if (follow) {
    const l = map.layers?.find((x) => x.id === layer);
    if (!l?.lighting) return d;
    delete l.lighting;
    if (!l.controls.length) map.layers = map.layers!.filter((x) => x.id !== layer);
    if (map.layers && !map.layers.length) delete map.layers;
  } else {
    if (hasOwnLighting(map, layer)) return d;
    writeLighting(map, layer, clone(effectiveLighting(map, layer) ?? DEFAULT_LIGHTING));
  }
  return { ...d, map, dirty: true };
}

/** Base layer: deleting the record = leave the lights alone. */
export function clearBaseLighting(d: Draft): Draft {
  if (!d.map || d.selection.layer !== 0 || !d.map.lighting) return d;
  const map = clone(d.map);
  delete map.lighting;
  return { ...d, map, dirty: true };
}

function writeLighting(map: HostKeymap, layer: number, record: LayerLighting) {
  if (layer === 0) { map.lighting = record; return; }
  map.layers ??= [];
  let l = map.layers.find((x) => x.id === layer);
  if (!l) { l = { id: layer, controls: [] }; map.layers.push(l); map.layers.sort((a, b) => a.id - b.id); }
  l.lighting = record;
}
```

`HostLayer.controls` is `#[serde(default)]` in Rust, so an empty array could be omitted, but layers created by `writable()` already carry `controls: []`; stay consistent with that.

- [ ] **Step 3: Run** `npm test && npm run check`, all green (the existing cases are unaffected).
- [ ] **Step 4: Commit** `git add ui && git commit -m "feat(ui): lighting edits in the keymap draft reducer"` (with Co-Authored-By).

---

### Task 7: Backlight strip component + light ring preview on the device render

**Files:**
- Create: `ui/src/components/BacklightStrip.svelte`
- Modify: `ui/src/pages/Keymap.svelte`, `ui/src/lib/i18n.ts`, `ui/src/components/DeviceView.svelte` (light ring brightness)
- Test: `ui/src/pages/__tests__/backlight.test.svelte.ts`

**Interfaces:**
- `BacklightStrip` props: `{ layer: number; lighting: LayerLighting | null; own: boolean; onEffect: (light: number, patch: Partial<LightEffect>) => void; onFollow: (follow: boolean) => void; onClearBase: () => void }`; internal `expanded` state.
- `DeviceView` props become `{ lights: LightEffect[] | null; selectedIndex; onPick }`: `null` or `mode === "off"` is unlit; `solid` is lit, with opacity following the brightness (0.3–1); `breathe` is a breathing animation, with amplitude following the brightness.

- [ ] **Step 1: Write the failing component test**

```ts
import { describe, it, expect, afterEach } from "vitest";
import { mount, unmount, flushSync } from "svelte";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import Keymap from "../Keymap.svelte";
import { initialDraft, loadSaved, type Draft } from "../../model/draft";
import type { HostKeymap } from "../../model/keymap";
import { setLang } from "../../lib/i18n";

const load = (): HostKeymap => JSON.parse(readFileSync(resolve(__dirname, "../../../../docs/examples/layer-backlight.json"), "utf8"));
let app: ReturnType<typeof mount> | undefined;
afterEach(() => { if (app) unmount(app); app = undefined; document.body.innerHTML = ""; });
const buttons = () => [...document.querySelectorAll("button")] as HTMLButtonElement[];
const byText = (t: string) => buttons().find((b) => b.textContent?.trim() === t);

describe("backlight strip", () => {
  it("shows the effective lighting, expands an editor and writes the draft", () => {
    setLang("zh");
    const draft = $state<{ v: Draft }>({ v: loadSaved(initialDraft(), load()) });
    app = mount(Keymap, { target: document.body, props: { get draft() { return draft.v; }, set draft(d: Draft) { draft.v = d; }, snapshot: null } });
    flushSync();
    expect(document.body.textContent).toContain("本层背光");
    expect(document.querySelectorAll(".strip .dot[data-mode=solid]")).toHaveLength(3);
    expect(document.querySelectorAll(".device .spot[data-mode=solid]")).toHaveLength(3);
    byText("编辑…")!.click();
    flushSync();
    const rows = document.querySelectorAll(".editor .light");
    expect(rows).toHaveLength(4);
    (rows[3]!.querySelector("button[data-mode=breathe]") as HTMLButtonElement).click();
    flushSync();
    expect(draft.v.map!.lighting!.lights[3]!.mode).toBe("breathe");
    expect(draft.v.dirty).toBe(true);
    expect(document.querySelectorAll(".device .spot[data-mode=breathe]")).toHaveLength(1);
  });
  it("layer 1 follows layer 0 when its record is removed", () => {
    setLang("zh");
    const draft = $state<{ v: Draft }>({ v: loadSaved(initialDraft(), load()) });
    app = mount(Keymap, { target: document.body, props: { get draft() { return draft.v; }, set draft(d: Draft) { draft.v = d; }, snapshot: null } });
    flushSync();
    ([...document.querySelectorAll(".seg button")].find((b) => b.textContent?.trim() === "1") as HTMLButtonElement).click();
    flushSync();
    expect(document.querySelectorAll(".strip .dot[data-mode=breathe]")).toHaveLength(3);
    byText("编辑…")!.click();
    flushSync();
    const follow = document.querySelector(".editor input[data-role=follow]") as HTMLInputElement;
    expect(follow.checked).toBe(false);
    follow.click();
    flushSync();
    expect(draft.v.map!.layers!.find((l) => l.id === 1)!.lighting).toBeUndefined();
    expect(document.querySelectorAll(".strip .dot[data-mode=solid]")).toHaveLength(3);
  });
});
```

Run: `npx vitest run src/pages/__tests__/backlight.test.svelte.ts` → fails (there is no backlight strip).

- [ ] **Step 2: `BacklightStrip.svelte`**

```svelte
<script lang="ts">
  import { t } from "../lib/i18n";
  import { LIGHT_NAMES } from "../model/labels";
  import type { LayerLighting, LightEffect, LightMode } from "../model/keymap";
  let { layer, lighting, own, onEffect, onFollow, onClearBase }: { layer: number; lighting: LayerLighting | null; own: boolean; onEffect: (light: number, patch: Partial<LightEffect>) => void; onFollow: (follow: boolean) => void; onClearBase: () => void } = $props();
  let expanded = $state(false);
  const MODES: LightMode[] = ["off", "solid", "breathe"];
  const modeName: Record<LightMode, string> = { off: "关", solid: "常亮", breathe: "呼吸" };
  const summary = $derived(!lighting ? (layer === 0 ? t("未设置（不管灯）") : t("跟随 Layer 0")) : lighting.lights.map((l, i) => `${t(LIGHT_NAMES[i]!)} ${t(modeName[l.mode])}`).join(" · "));
  const maxBrightness = $derived(lighting ? Math.max(...lighting.lights.map((l) => l.brightness)) : 0);
</script>

<div class="wrap">
  <div class="strip">
    <span class="title">{t("本层背光")}</span>
    {#if lighting}
      {#each lighting.lights as l, i}
        <span class="dot" data-mode={l.mode} title={`${t(LIGHT_NAMES[i]!)} · ${t(modeName[l.mode])} · ${l.brightness}`}></span>
      {/each}
    {/if}
    <span class="sum">{summary}</span>
    {#if lighting}<span class="muted">{t("亮度")} {maxBrightness}</span>{/if}
    {#if layer !== 0 && !own}<span class="muted">▽</span>{/if}
    <button onclick={() => (expanded = !expanded)}>{expanded ? t("收起") : t("编辑…")}</button>
  </div>
  {#if expanded}
    <div class="editor">
      {#each [0, 1, 2, 3] as i}
        {@const l = lighting?.lights[i] ?? { mode: "off", brightness: 0 }}
        <div class="light">
          <span class="name">{t(LIGHT_NAMES[i]!)}</span>
          <span class="seg">
            {#each MODES as m}<button data-mode={m} class:on={l.mode === m} onclick={() => onEffect(i, { mode: m })}>{t(modeName[m])}</button>{/each}
          </span>
          <input type="range" min="0" max="20" value={l.brightness} disabled={l.mode === "off"} oninput={(e) => onEffect(i, { brightness: Number((e.target as HTMLInputElement).value) })} />
          <span class="mono">{l.brightness}</span>
        </div>
      {/each}
      <div class="foot">
        {#if layer !== 0}
          <label><input type="checkbox" data-role="follow" checked={!own} onchange={(e) => onFollow((e.target as HTMLInputElement).checked)} /> {t("跟随 Layer 0")}</label>
        {:else if lighting}
          <button onclick={onClearBase}>{t("不管灯（删除本层背光）")}</button>
        {/if}
      </div>
    </div>
  {/if}
</div>

<style>
  .wrap { display: flex; flex-direction: column; align-items: flex-end; gap: 6px; }
  .strip { display: flex; align-items: center; gap: 8px; background: var(--card); border-radius: 8px; padding: 6px 10px; font-size: 13px; }
  .title { color: var(--muted); }
  .dot { width: 10px; height: 10px; border-radius: 50%; background: #55555d; display: inline-block; }
  .dot[data-mode="solid"] { background: var(--accent); }
  .dot[data-mode="breathe"] { background: var(--accent); animation: breathe 1.8s ease-in-out infinite; }
  .sum { max-width: 360px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .muted { color: var(--muted); }
  .strip button { padding: 4px 10px; font-size: 13px; }
  .editor { background: var(--panel); border: 1px solid var(--line); border-radius: 10px; padding: 10px 14px; display: flex; flex-direction: column; gap: 8px; min-width: 460px; }
  .light { display: grid; grid-template-columns: 48px auto 1fr 28px; align-items: center; gap: 10px; }
  .name { color: var(--muted); font-size: 13px; }
  .seg { display: inline-flex; background: var(--card); border-radius: 8px; padding: 3px; gap: 2px; }
  .seg button { background: none; padding: 4px 10px; font-size: 13px; }
  .seg button.on { background: var(--accent); color: var(--accent-text); }
  .mono { font-family: var(--mono); font-size: 12.5px; text-align: right; }
  .foot { display: flex; justify-content: flex-end; font-size: 13px; color: var(--muted); }
  @keyframes breathe { 0%, 100% { opacity: .3; } 50% { opacity: 1; } }
</style>
```

Add to `EN` in `i18n.ts`: `"未设置（不管灯）": "Not set (lights untouched)"`, `"亮度": "Brightness"`, `"收起": "Collapse"`, `"关": "Off"`, `"常亮": "Solid"`, `"呼吸": "Breathe"`, `"不管灯（删除本层背光）": "Leave lights alone (remove this layer's backlight)"`, `"键 1": "Key 1"`, `"键 2": "Key 2"`, `"键 3": "Key 3"`, `"旋钮": "Knob"`. (`"本层背光"`, `"编辑…"` and `"跟随 Layer 0"` are already in the table.) `modeName[...]` and `LIGHT_NAMES[i]` are not calls with literals, so confirm by hand that all of these keys are in `EN`; the i18n scan test from Task 6 can only catch literals.

- [ ] **Step 3: `DeviceView` light rings by effect and brightness**

Change the props to `lights: LightEffect[] | null`; `ring(i)` returns `lights?.[i]?.mode ?? "off"`; add brightness to the light ring style:

```svelte
<button class="spot" class:sel={selectedIndex === i} data-mode={ring(i)} style:--glow={String(0.3 + 0.7 * ((lights?.[i]?.brightness ?? 0) / 20))} … >
```

CSS: `.spot[data-mode="solid"] { box-shadow: 0 0 0 3px var(--accent), 0 0 14px 3px rgba(242,201,181,.55); opacity: var(--glow, 1); }`; the `breathe` animation stays, and where `opacity` is controlled by the animation it is enough to let `animation` override it (for simplicity, the breathing amplitude does not follow the brightness).

- [ ] **Step 4: Wire into `Keymap.svelte`**

```svelte
  import BacklightStrip from "../components/BacklightStrip.svelte";
  import { effectiveLighting, hasOwnLighting, setLightEffect, setFollowBase, clearBaseLighting } from "../model/draft";
  const lighting = $derived(map ? effectiveLighting(map, sel.layer) : null);
  const lights = $derived(lighting?.lights ?? null);
```

Delete the old `lights` placeholder line; change `<LayerBar …>` to:

```svelte
  <LayerBar layer={sel.layer} onSelect={(l) => { draft = select(draft, { ...sel, layer: l }); }}>
    {#snippet right()}
      <BacklightStrip layer={sel.layer} {lighting} own={hasOwnLighting(map, sel.layer)}
        onEffect={(i, p) => (draft = setLightEffect(draft, i, p))}
        onFollow={(f) => (draft = setFollowBase(draft, f))}
        onClearBase={() => (draft = clearBaseLighting(draft))} />
    {/snippet}
  </LayerBar>
```

The way `DeviceView` receives `{lights}` stays the same (the type has changed).

- [ ] **Step 5: Run** `npm test && npm run check && npm run build`; take a look in the browser (`npm run dev`, mock): the backlight strip is on the right of the Layer bar, clicking "Edit…" expands four rows, and switching to Layer 1 makes the three keys on the render breathe.
- [ ] **Step 6: Commit** `git add ui && git commit -m "feat(ui): per-layer backlight strip with inline editor and live light rings"` (with Co-Authored-By).

---

### Task 8: Runtime active layer highlight, mock validation, hardware checklist

**Files:**
- Modify: `ui/src/components/LayerBar.svelte` (small dot for active layers), `ui/src/App.svelte` (subscribe to the `layers` event), `ui/src/pages/Keymap.svelte` (pass `activeLayers` through), `ui/src/lib/tauri.ts` (mock validation gains brightness and number of lights)
- Test: `ui/src/lib/__tests__/tauri.test.ts`, `ui/src/pages/__tests__/keymap.test.svelte.ts`

**Interfaces:**
- `LayerBar` props gain `active?: number[]`: the buttons of the layers in the set carry a small dot (the MO layers currently held on the device).
- `Keymap.svelte` props gain `activeLayers: number[]`.

- [ ] **Step 1: Write the failing tests**

Append to `tauri.test.ts`:

```ts
  it("mock validation rejects bad lighting like Rust does", async () => {
    const map = await api.getKeymap();
    await expect(api.validateKeymap({ ...map, lighting: { lights: [{ mode: "solid", brightness: 21 }, { mode: "off", brightness: 0 }, { mode: "off", brightness: 0 }, { mode: "off", brightness: 0 }] } })).rejects.toMatch(/0–20/);
    await expect(api.validateKeymap({ ...map, lighting: { lights: [{ mode: "solid", brightness: 1 }] } })).rejects.toMatch(/four lights/);
  });
```

Append a case to `keymap.test.svelte.ts`:

```ts
  it("marks active layers on the layer bar", () => {
    setLang("zh");
    const draft = $state<{ v: Draft }>({ v: loadSaved(initialDraft(), load()) });
    app = mount(Keymap, { target: document.body, props: { get draft() { return draft.v; }, set draft(d: Draft) { draft.v = d; }, snapshot: null, activeLayers: [2] } });
    flushSync();
    const two = [...document.querySelectorAll(".seg button")].find((b) => b.textContent?.trim() === "2")!;
    expect(two.querySelector(".live")).toBeTruthy();
  });
```

Run both files → they fail.

- [ ] **Step 2: Implement**

Add to `mockValidate` in `tauri.ts`:

```ts
  for (const rec of [map.lighting, ...(map.layers ?? []).map((l) => l.lighting)]) {
    if (!rec) continue;
    if (rec.lights.length !== 4) throw "A backlight record must have four lights.";
    if (rec.lights.some((l) => l.brightness < 0 || l.brightness > 20)) throw "Backlight brightness must be between 0 and 20.";
  }
```

`LayerBar.svelte`: props gain `active = [] as number[]`, `{l}{#if active.includes(l)}<i class="live"></i>{/if}` inside the button, style `.live { display:inline-block; width:6px; height:6px; border-radius:50%; background: var(--ok); margin-left: 6px; vertical-align: middle; }`.

`Keymap.svelte`: props gain `activeLayers = [] as number[]`, passed to `LayerBar`. `App.svelte`: `let activeLayers = $state<number[]>([])`; `activeLayers = snapshot?.activeLayers ?? []` in `refresh()`; `if (e.kind === "layers") activeLayers = e.active;` in the `subscribe` callback; `<Keymap bind:draft {snapshot} {activeLayers} />`.

- [ ] **Step 3: Run** `npm test && npm run check && npm run build`; `cargo build --release -p halokey-app`.

- [ ] **Step 4: Hardware checklist (this machine, record each item in the commit message)**

1. Start with the existing `~/.config/halokey/keymap.json` (no `lighting`): the device lights are exactly as before the start; stderr with `HALOKEY_DEBUG=1` has no mention of "backlight" at all.
2. Keymap page, Layer 0: the backlight strip shows "Not set (lights untouched)"; click "Edit…" → set key 1 to solid 20 → save → key 1 on the device is solid (the other lights do not change).
3. Layer 1: the backlight strip shows "Follow Layer 0 ▽"; edit → stop following → three keys breathe → save; assign MO(1) to the single press of key 3 (Layer 0) → save; hold key 3: the three keys breathe, a green dot appears on 1 in the Layer bar, and the light rings on the render change along; release: back to the lights of Layer 0, and the green dot disappears.
4. Press key 3 five times quickly: the lights finally settle on the Layer 0 state, and stderr has no "Backlight write failed".
5. Hold key 3 while the key unit is asleep (wait for it to enter standby first): the first press is output directly by the device, after that the lights switch correctly, and the log has at most one failure.
6. Unplug the receiver and plug it back in: the Layer 0 backlight is automatically written back once after reconnecting.
7. English interface: the backlight strip, editor and light names are all in English.

- [ ] **Step 5: Commit and push**

```bash
git add -A && git commit -m "feat(ui): live active-layer marks; mock lighting validation; phase 2 complete

Co-Authored-By: Claude Fable 5.1 <noreply@anthropic.com>" && git push origin main
```

---

## Self-check record

- Spec coverage: §4.1 backlight strip (Task 7), §4.2 live light ring preview (Task 7), §7 data model and runtime rules (Tasks 1, 3, 4), §8 `effectiveLighting` and the `layers` event (Tasks 4, 5, 8), §10 the three Rust test items (Task 1 resolution, Task 1 round trip, Task 3 debounce with a fake clock) and the TS reducer tests (Task 6), §11 example upgrade (Task 2), §12 phase 2 scope. Writing the settings page's "lighting mode / all-on brightness" belongs to phase 5 and is not touched here.
- Type consistency: `LayerLighting { lights: [LightEffect; 4] }` ↔ TS `{ lights: LightEffect[] }`; serde `lowercase` of `LightMode` ↔ TS `"off"|"solid"|"breathe"`; `Snapshot.effective_lighting` ↔ `UiSnapshot.effectiveLighting`; `Event::Layers(Vec<u8>)` ↔ `{ kind: "layers", active }`; the function names from Task 6 are the same in Tasks 7 / 8.
- The five Review Focus items: 1 → Task 1 round trip + Task 3 `nothing_is_written_without_a_record`; 2 → Task 3 `release_writes_layer0_back` / `press_and_quick_release_collapse_into_one_write`; 3 → Task 3 `failure_forgets_last_written…` + the Task 4 failure branch; 4 → Task 6 `follow toggles…`; 5 → Task 1 `brightness_above_20_is_rejected` + Task 8 mock validation.
- Filled in after execution (2026-10-18): two assumptions of this plan were disproved on hardware — (1) §7 "keep `work_time`, do not touch the global mode" cannot produce a visible backlight: in work mode a light effect shows for only `work_time` seconds, and modes 0 / 1 ignore the per-light settings; the implementation now writes `work_time=255` for lit lights and writes mode 2 whenever there is a record; (2) pressing / releasing MO produces no gesture transition, so `refresh_layers()` must be called after every key event and cannot hang only on `apply()`. In addition, the key 1 light of the AU05 is not visible; brightness 2 / 20 differ to the naked eye. Review fixes: failed retries gain a 10 s backoff; a wrong number of lights goes through a raw JSON pre-check that gives a readable error; after the settings page writes the lights directly, the runtime invalidates its cache.
- Known parts without automated tests: the runtime wiring of Task 4 (needs a fake device backend), covered by items 1–6 of the hardware checklist; record per the Ruling during execution.
