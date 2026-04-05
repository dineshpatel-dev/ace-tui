# slick-tui

`slick-tui` is a reusable terminal UI component crate.

## Goal

Build apps quickly with predictable, HTML-like control behavior:
- Reactive updates from models/services.
- Focus-aware input handling.
- Clear event propagation and bubbling.
- Consistent styling and borders.
- Reusable, composable controls.

## Core Design

The crate separates **state**, **rendering**, and **event routing**.

- `*State` structs are plain data models for controls.
- `draw_*` functions are pure render functions (state in, frame out).
- App runtime owns input dispatch and updates control state.

This keeps controls deterministic and easy to test.

## Component Model

Each component should support these behaviors by default:
- `reactive`: reflects latest model state immediately.
- `focusable`: can opt in/out (`focusable: bool` style behavior at control level).
- `selectable`: selected item(s) are exposed to parent/model.
- `scrollable`: keyboard + mouse wheel + scrollbar interactions.
- `styleable`: border, colors, hover, selected, focused styles.

Current border support:
- `Plain` (single line)
- `Rounded` (radius/curved corners)
- `None` (via `show_border: false` where applicable)

Planned standard:
- `Double` border variant across all border-capable controls.

## Event Flow

Intended flow for apps using `tui-core`:
1. Input event arrives (`Key`, `Mouse`, timer tick, background update).
2. Route to focused control first.
3. If not handled, bubble to parent/container.
4. If a modal is open, modal gets first chance and traps input.
5. Mutations update model/service state.
6. UI redraw reflects new state.

### Eventing Examples

#### 1) Key Event with Bubbling (3 controls)

Layout:
- Left: `ListView` (symbols)
- Right top: `SelectBox`
- Right bottom: `TableView`

Focus is on `TableView`.

```text
Key: Down
  |
  v
[App Runtime]
  |
  v
[Focused Control: TableView] --handled--> scroll row +1
  |
  +--not handled--> [Parent Container] --> [App-level fallback]
```

If `TableView` handles `Down`, bubbling stops.
If not, parent/container may remap it (for example, to focus movement).

## License

This repository is released under a custom non-commercial source license.

- Non-commercial use is permitted under the terms in [LICENSE](LICENSE)
- Commercial or product use requires a separate paid commercial license
- Attribution to Dinesh Patel and `slick-tui` is required

See [LICENSE](LICENSE) and [COMMERCIAL.md](COMMERCIAL.md).

#### 2) Mouse Move Hover (List/Table)

```text
MouseMoved(x,y)
  |
  v
[App Runtime hit-test]
  |
  +--> list_row_index_from_point(...)  -> ListViewState.hovered_row = Some(i)
  |
  +--> table_row_index_from_point(...) -> TableViewState.hovered_row = Some(j)
  |
  v
next draw_* uses hovered_row -> background highlight (indexed color 18)
```

Hover is visual state only; selection changes only on click/confirm.

#### 3) Select Dropdown + Reactive Label/Table (3 controls)

Controls:
- `SelectBox` (source)
- `Label` (reactive selected value)
- `TableView` (history of selections)

```text
Enter/click on Select option
  |
  v
[SelectBox] -> SelectAction::Confirm
  |
  v
[EventBus<SelectChanged>] publish {key,value}
  |
  v
[Subscriber/model] updates:
  - label_text = \"Option 12 (k12)\"
  - history_rows.push([#, key, value])
  |
  v
draw_label + draw_table_view reflect latest state
```

This is the standard reactive pattern in `tui-core` apps:
control interaction -> domain/UI event -> model update -> redraw.

#### 4) Modal Trap Example

```text
Key: Esc
  |
  v
[Modal Open? yes] -> modal handles Esc -> closes modal
  |
  v
event consumed (app does not quit)
```

Only when no modal handles `Esc` should app-level quit run.

## Focus and Propagation

- Focus is explicit and managed by a focus ring / focus manager.
- Clicking a control can move focus to that control.
- Only focused controls should react to keyboard navigation.
- Mouse wheel can route to hovered scroll pane even without focus.
- `Esc` should close modal first; app quit only when no modal handles it.

## Reactivity and Services

Use model/service + event bus pattern:
- Background services fetch/update data.
- Services publish domain events.
- UI state subscribes and updates control state.
- Controls remain dumb renderers + local interaction state.

Recommended:
- Keep network/disk IO out of draw functions.
- Keep expensive transforms in services or model layer.
- Keep derived view-models cached where useful.

## Generic Building Blocks

`tui-core` is expected to provide reusable primitives:
- Borders/padding.
- Focus helpers.
- Scroll pane + scrollbars (vertical/horizontal, drag/click/wheel).
- Overlay/modal behavior.
- List/table/select/label/checkbox/progress controls.
- Hit-testing helpers for hover/click row selection.

## UX Standards

- Hover highlighting uses a subtle background (e.g. indexed color `18`).
- Numeric table values are right-aligned.
- Column separators are subtle and style-configurable.
- Title rows support status text on the right.
- Dropdowns/modal overlays must fully cover underlying content.

## Writing Apps With tui-core

A typical app loop:
1. Build `ModelService` (state + commands).
2. Poll input and service events.
3. Dispatch to focused control, then bubble if needed.
4. Apply command to model.
5. Render controls from model state.

This keeps apps small, predictable, and easy to extend.
