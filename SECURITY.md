# Security Policy

## Reporting

Report vulnerabilities privately to Mohamed.Hammad@SpacecraftSoftware.org,
or through GitHub's private vulnerability reporting on
`Spacecraft-Software/Telltale`. Do not open a public issue.

Expect an acknowledgement within 14 days. This is a hobby project; fixes
follow at hobby pace, with priority given to issues that let another local
user or process affect the system through Telltale.

## Scope

Telltale reads environment variables, connects to the local Wayland socket,
the local X server socket and the system and session D-Bus, and reads the
user's X authority file. It opens no network connections, never contacts a
remote `DISPLAY`, writes no files and needs no privileges. In scope: crashes,
hangs or misbehavior caused by hostile environment values, protocol messages
or D-Bus replies, and any path that opens a non-local socket.

## Supported versions

Only the latest release, and `main`, receive fixes.

## Disclosure

Coordinated: details are published with the fix, or after 90 days, whichever
comes first. Reporters are credited in the advisory and `CHANGELOG.md` unless
they ask not to be.
