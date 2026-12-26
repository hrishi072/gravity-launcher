# Releasing

## Steps
1. Add a `## X.Y.Z - DATE` section to `CHANGELOG.md`. It becomes the release text. Commit it and wait for a green CI run on `main`.
2. Run `packaging/release.sh X.Y.Z`. It sets the version everywhere, commits, and creates a signed tag. It pushes nothing.
3. Run the push command it prints.

## What the pipeline does
| Job | Fails when |
|---|---|
| Check the tag | versions differ, the commit is not on `main`, or the tag or commit is not verified |
| CI | format, lint, a test, a package build or an install fails, on x86_64 or ARM |
| Sign and publish | the secret key is not the one in `site/gravity-launcher.asc`, or a signature is wrong |
| Update the zypper repository | the website does not offer the new version after 10 minutes |
| Install as a user would | zypper cannot install the published package, or the CLI does not run |

## When it fails
- Before "Sign and publish": nothing is public. Fix it on `main` and release the next patch version.
- After it: the release page exists. Re-run the failed job, or publish a higher version. Do not replace files of a published release.
- For a few minutes after a release, zypper may report a bad signature, because GitHub's cache mixes old and new metadata. Refreshing later fixes it.

## The signing key
Fingerprint `597E 66A1 6D37 5A53 2BEC  5DB0 C381 2E49 DFEF 12C0`, valid until 2031-12-25. The secret half is in `~/.local/share/gravity-launcher-signing` on the maintainer's machine, and in the secret `SIGNING_KEY` of the GitHub environment `release`, which only `v*` tags can use.

- Back up that folder offline. It also holds the revocation certificate.
- Before it expires: extend it with `gpg --quick-set-expire`, export the public half to `site/gravity-launcher.asc`, and update the secret.
- If it leaks: revoke it, create a new key, replace the public half and the secret, publish a new release, and announce the new fingerprint.
