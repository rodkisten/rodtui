# Kitchen sink

Run `bash examples/kitchen-sink/run.sh data` for automated data assertions, `bash examples/kitchen-sink/run.sh menu` for manual navigation, or `bash examples/kitchen-sink/run.sh menu --fullscreen` to compare terminal modes. `scale` exercises 10,000 menu records. Set RODTUI_BIN to an absolute binary path. Test resize, cancellation, duplicate labels, disabled nodes (currently hidden), Unicode, nested navigation and stdout cleanup manually. Other widgets are not yet covered.
