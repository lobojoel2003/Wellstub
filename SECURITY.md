# Security policy

Wellstub handles private financial records, so security reports are taken
seriously.

## Supported versions

Security fixes go into the latest release. Please update before reporting.

| Version | Supported |
|---|---|
| 1.x (latest) | Yes |
| older | No |

## Reporting a vulnerability

Please **do not open a public issue**. Report privately through
[GitHub security advisories](https://github.com/lobojoel2003/Wellstub/security/advisories/new).
Include the version and build (from *About*), your operating system, and steps
to reproduce. Do not include real statements; a fictional or redacted file is
enough.

You can expect an acknowledgement within a week and a fix or a plan within 30
days for confirmed issues.

## Design notes

- The app makes no network requests. Its content security policy allows
  connections only to the app's own IPC channel.
- Data lives in one SQLite file in the app data folder (shown in *Settings*).
  It is not encrypted; protect it with your operating system's disk encryption
  and account password.
- **Parser plugins are code.** Files in the parsers folder run as Python with
  your permissions when you import statements. Only add parsers from sources
  you trust, and read them first; they are short.
- Installers are not yet code-signed. Verify downloads against
  `SHA256SUMS.txt` on the release page.
