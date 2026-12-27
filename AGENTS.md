# Agent instructions

## Installer builds

- When a task asks for an installer or a build that the user can install, prioritize producing the installer for the current operating system and host architecture. Honor an explicitly requested platform, architecture, app variant, or output format.
- Keep the Tauri and Slint builds separate. Use the existing project build scripts and release configuration to select the requested variant and packaging format.
- For Tauri on Windows, use `scripts/build-windows.ps1`. On Ubuntu or Debian, use `scripts/build-ubuntu.sh`. On macOS, use the Tauri build workflow to produce a DMG. For Slint, use `scripts/package-slint.ps1` with the appropriate target and version.
- Verify that the requested installer was generated and report its path and any relevant build or verification limitations. If the current environment cannot build the requested platform, report the blocker and use the appropriate platform's CI workflow when it is available and authorized.
- Producing an installer does not imply installing or launching it. Only install or launch it when the task authorizes that action.
