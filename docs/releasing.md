# Releasing

Wellstub follows [Semantic Versioning](https://semver.org). The version lives in
[`VERSION`](../VERSION) and is copied into every manifest by
`scripts/version.py`; CI fails if they ever disagree.

| Change | Bump |
|---|---|
| A parser-API or JSON-output change that breaks existing plugins | major |
| New checks, parsers, exports or screens | minor |
| Fixes | patch |

## Steps

1. Make sure `main` is green.
2. Bump every manifest:

   ```bash
   python scripts/version.py bump 1.1.0
   ```

3. In `CHANGELOG.md`, rename *Unreleased* to `## [1.1.0] - YYYY-MM-DD`, add a new
   empty *Unreleased* above it, and update the links at the bottom.
4. Check, commit and tag:

   ```bash
   python scripts/version.py check
   git commit -am "Release 1.1.0"
   git tag -a v1.1.0 -m "Wellstub 1.1.0"
   git push origin main v1.1.0
   ```

The **Release** workflow then:

1. checks the tag matches `VERSION` and creates a draft release with the
   changelog section as notes;
2. builds the `wellstub-extract` sidecar and the app on Linux (`.deb`, `.rpm`,
   `.AppImage`), macOS on Apple silicon and Intel (`.dmg`) and Windows
   (`.msi`, `-setup.exe`), stamped with the run number as the build number;
3. builds the `wellstub-parsers` wheel and source distribution;
4. uploads `SHA256SUMS.txt` and publishes the release.

If a platform's job never gets a runner (GitHub's macOS queues sometimes
cancel jobs), the release is still published with the other platforms. Re-run
the failed job from the Actions tab; it uploads its installer and refreshes
`SHA256SUMS.txt`.

To rebuild an existing tag, run the workflow by hand from the Actions tab with
the tag as input.

## Build numbers

Every CI run stamps its `github.run_number` and commit into the binary. Linux
and Windows builds from `main` are uploaded as workflow artifacts named
`Wellstub-<version>+build.<run>-<target>`, so any build can be traced to its
commit from *About*. macOS is built only by the release workflow, because
GitHub's Apple-silicon runners are often queued for a long time.
