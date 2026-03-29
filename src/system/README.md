# System

This directory contains toolkit-level system concerns.

Current contents:
- `AppRoot`
- `Id`
- `FocusRing`

`AppRoot` is responsible for:
- terminal lifecycle
- alternate screen setup/teardown
- raw mode
- event loop
- translating terminal input into UI events
- dispatching semantic UI actions to registered callbacks

`Id` is the shared identifier type used by components and layouts.

`FocusRing` contains focus-order helpers that are not themselves UI controls.

This directory should contain:
- app root/runtime lifecycle code
- shared ID types
- focus/navigation helpers
- future system-level services used by the framework

This directory should not contain:
- UI control implementations
- layout engines
- themes
