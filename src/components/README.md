# Components

This directory contains the reusable UI controls and containers that make up the toolkit.

Examples:
- `Pane`
- `SplitPane`
- `Button`
- `CheckBox`
- `Label`
- `ListView`
- `SelectBox`
- `ProgressBar`
- `TableView`

General rules:
- controls implement the widget traits from `traits.rs`
- containers delegate layout to the layout engine in `../layouts`
- controls emit semantic UI actions
- application code wires those actions to domain behaviour

This directory should contain:
- controls
- containers
- rendering primitives directly used by controls

This directory should not contain:
- application-specific logic
- showcase/demo orchestration
- terminal lifecycle management

Terminal lifecycle and app root concerns live under `../system`.
