# Themes

This directory contains theme and palette definitions.

Current contents:
- `Theme`
- `ButtonPalette`

Theme responsibilities:
- border colours
- focus colours/modifiers
- normal/background colours
- semantic colours such as primary, warning, error
- component palette defaults such as button palettes and default padding

The theme system is inherited through render context.

That means:
- a parent component provides theme context
- child components use that theme unless they override it locally

This directory should contain:
- theme structs
- palette structs
- theme defaults
- future theme loading or theme composition logic

It should not contain:
- showcase-specific theme presets
- application-specific branding themes

Showcase presets belong in the showcase crate, not here.
