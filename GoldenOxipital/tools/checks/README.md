# Checks without Unity

Golden Oxipital against the fake Unity scene of Oxipital Live (`Oxipital-Packages/Live/Tests~/harness`, a LiveServer
on port 9020 driven by stub UnityEngine types):

```sh
# 1. fake Unity (Oxipital-Packages, branch GoldenOxipital)
cd Oxipital-Packages/Live/Tests~/harness && dotnet build && dotnet bin/Debug/net8.0/harness.dll &
# 2. Golden Oxipital, headless (UI on http://127.0.0.1:7010)
cargo run -p GoldenOxipital -- --headless &
# 3. checks
python3 api_checks.py          # values both ways, groups, presets, gradients (PASS / FAIL)
python3 restore_check.py <harness folder>   # kills and restarts the harness: Golden restores counts and values
node browser_check.cjs         # workbench + 3D view + live inspector in Chromium (Playwright)
```

`api_checks.py` reads the Golden graph through `/api/ui/snapshot`, which is cached per authored version: values
that Unity moves during a preset transition show there only at the end (the workbench gets them live over its
WebSocket, as `browser_check.cjs` shows).
