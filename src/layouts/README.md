# Layouts

This directory contains the layout engine used by container components such as `Pane`.

The current built-in layouts are:
- `FlowLayout`
- `FlexLayout`
- `BorderLayout`
- `BorderRowLayout`
- `GridLayout`

Custom layouts are supported by implementing the `Layout<Id>` trait in your own code.

## Core Model

The model is:
- `Pane` owns children
- the active layout owns placement rules
- `Pane::add(...)` adds the child to the pane and registers the child ID with the current layout
- explicit placement is done through `pane.layout_as_mut::<YourLayout>()`

That means the user does not define the same child twice.

## Layout Trait

The layout contract is in [mod.rs](./mod.rs).

```rust
pub trait Layout<Id>: Any {
    fn add_child(&mut self, id: &Id);
    fn remove_child(&mut self, id: &Id);
    fn replace_child(&mut self, old_id: &Id, new_id: &Id);
    fn child_areas(&self, area: Rect, children: &[LayoutItem<Id>]) -> Vec<(Id, Rect)>
    where
        Id: Clone;
    fn preferred_size(&self, children: &[LayoutItem<Id>]) -> ComponentSize;
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}
```

`Pane` uses this trait internally. `Pane` does not implement placement logic itself.

## Using a Built-In Layout

`Pane` defaults to `FlowLayout`, so this works with no explicit layout setup:

```rust
use tui_core::components::button::Button;
use tui_core::components::pane::Pane;
use tui_core::system::Id;

let pane = Pane::new(Id::tag("buttons"))
    .add(Button::success(Id::tag("ok")).with_text("&Ok"))
    .add(Button::secondary(Id::tag("cancel")).with_text("&Cancel"));
```

If you want another layout, pass the layout instance directly:

```rust
use tui_core::components::pane::Pane;
use tui_core::layouts::FlexLayout;
use tui_core::system::Id;

let pane = Pane::new(Id::tag("column"))
    .with_layout(FlexLayout::VERTICAL);
```

## FlowLayout

`FlowLayout` places children left-to-right and wraps onto the next row when needed.

This is the default layout.

Explicit configuration:

```rust
use tui_core::components::pane::Pane;
use tui_core::layouts::FlowLayout;
use tui_core::system::Id;

let pane = Pane::new(Id::tag("flow"))
    .with_layout(FlowLayout { gap_x: 2, gap_y: 1 });
```

### Behaviour

- children are placed left-to-right
- rows wrap automatically
- `gap_x` controls horizontal spacing
- `gap_y` controls vertical spacing between wrapped rows

## FlexLayout

`FlexLayout` places children on one axis only:
- horizontal
- vertical

```rust
use tui_core::components::pane::Pane;
use tui_core::layouts::FlexLayout;
use tui_core::system::Id;

let pane = Pane::new(Id::tag("column"))
    .with_layout(FlexLayout::VERTICAL);
```

### Behaviour

- no wrapping
- `gap` controls spacing between children
- `justify` controls how remaining space is distributed

## BorderLayout

`BorderLayout` divides the container into five regions:
- `North`
- `South`
- `East`
- `West`
- `Center`

Use it for:
- application shells
- sidebars
- master/detail layouts
- west/center screens

Example using add order:

```rust
use tui_core::components::pane::Pane;
use tui_core::layouts::{BorderLayout, BorderRegion};
use tui_core::system::Id;

let pane = Pane::new(Id::tag("screen"))
    .with_layout(BorderLayout::default().with_auto_regions([
        BorderRegion::West,
        BorderRegion::Center,
    ]))
    .add(Pane::new(Id::tag("sidebar")).with_width(30))
    .add(Pane::new(Id::tag("content")));
```

Resizable regions:

```rust
use tui_core::components::pane::Pane;
use tui_core::layouts::{BorderLayout, BorderRegion};
use tui_core::system::Id;

let pane = Pane::new(Id::tag("screen"))
    .with_layout(
        BorderLayout::default()
            .with_resizable(BorderRegion::West, 20, Some(60))
            .add(BorderRegion::West, Pane::new(Id::tag("sidebar")).with_width(30))
            .add(BorderRegion::Center, Pane::new(Id::tag("content"))),
    );
```

Example using explicit region assignment:

```rust
use tui_core::components::pane::Pane;
use tui_core::layouts::{BorderLayout, BorderRegion};
use tui_core::system::Id;

let mut pane = Pane::new(Id::tag("screen"))
    .with_layout(BorderLayout::default())
    .add(Pane::new(Id::tag("sidebar")).with_width(30))
    .add(Pane::new(Id::tag("content")));

let layout = pane
    .layout_as_mut::<BorderLayout<Id>>()
    .expect("border layout");
layout.set_region(Id::tag("sidebar"), BorderRegion::West);
layout.set_region(Id::tag("content"), BorderRegion::Center);
```

### Behaviour

- `North` and `South` use preferred height
- `West` and `East` use preferred width
- `Center` receives the remaining space
- `gap_x` and `gap_y` control spacing between regions
- optional region resizing is available for `North`, `South`, `East`, and `West`
- when a region is marked resizable, dragging its splitter updates the stored size override

If you do not place children explicitly, `BorderLayout` auto-assigns in this order:
- `West`
- `Center`
- `East`
- `North`
- `South`

## BorderRowLayout

`BorderRowLayout` divides one row into three regions:
- `Left`
- `Center`
- `Right`

Use it for title rows, status rows, and border chrome.

### Behaviour

- default child placement is `Left`
- `Center` children are centered as a group
- `Right` children are packed from the right edge inward
- preferred height is the tallest child

## GridLayout

`GridLayout` divides the container into rows and columns.

Each child may span:
- multiple rows
- multiple columns

Use it for:
- dashboards
- forms
- fixed panels
- table-like arrangement of widgets

Example:

```rust
use tui_core::components::pane::Pane;
use tui_core::layouts::{GridCell, GridLayout};
use tui_core::system::Id;

let mut pane = Pane::new(Id::tag("grid"))
    .with_layout(GridLayout::new(3, 3))
    .add(Pane::new(Id::tag("a")))
    .add(Pane::new(Id::tag("b")))
    .add(Pane::new(Id::tag("c")))
    .add(Pane::new(Id::tag("d")))
    .add(Pane::new(Id::tag("e")));

let layout = pane
    .layout_as_mut::<GridLayout<Id>>()
    .expect("grid layout");
layout.set_cell(Id::tag("a"), GridCell::new(0, 0));
layout.set_cell(Id::tag("b"), GridCell::new(0, 1).with_column_span(2));
layout.set_cell(Id::tag("c"), GridCell::new(1, 0).with_row_span(2));
layout.set_cell(Id::tag("d"), GridCell::new(1, 1));
layout.set_cell(Id::tag("e"), GridCell::new(1, 2));
```

### Behaviour

- `rows` and `columns` define the grid shape
- `gap_x` and `gap_y` define spacing between cells
- `GridCell` defines row, column, and spans
- children are auto-placed into the next free cell if not assigned explicitly

## Custom Layouts

You are not limited to the built-in layouts.

You can define your own layout in application code:

```rust
use std::any::Any;
use ratatui::layout::Rect;
use tui_core::layouts::{Layout, LayoutItem};
use tui_core::traits::ComponentSize;

struct MyLayout;

impl<Id: Clone + 'static> Layout<Id> for MyLayout {
    fn add_child(&mut self, _id: &Id) {}
    fn remove_child(&mut self, _id: &Id) {}

    fn child_areas(&self, area: Rect, children: &[LayoutItem<Id>]) -> Vec<(Id, Rect)> {
        children
            .iter()
            .map(|child| (child.id.clone(), area))
            .collect()
    }

    fn preferred_size(&self, children: &[LayoutItem<Id>]) -> ComponentSize {
        children
            .iter()
            .map(|item| item.size)
            .max_by_key(|size| (size.width, size.height))
            .unwrap_or(ComponentSize::new(1, 1))
    }

    fn as_any(&self) -> &dyn Any { self }
    fn as_any_mut(&mut self) -> &mut dyn Any { self }
}
```

Then use it directly:

```rust
let pane = Pane::new(Id::tag("custom"))
    .with_layout(MyLayout)
    .add(child_a)
    .add(child_b);
```

## Choosing a Layout

Use `FlowLayout` when:
- controls should wrap
- natural left-to-right placement is enough

Use `FlexLayout` when:
- controls must stay on one axis
- you want stack or row behaviour

Use `BorderLayout` when:
- the screen is region-based
- west/center or north/center/south structure matters

Use `GridLayout` when:
- cell placement matters
- row/column spans matter

## Current Limitations

The current layout system does not yet include:
- flex grow/shrink factors
- weighted grid rows/columns
- overlay/z-index layout behavior

Those should also live in this directory when they are added.
