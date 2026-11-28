Release and continuous integration
===================================

Two workflows in ``.github/workflows`` automate checks and distributions.
Both install the nightly toolchain requested by ``rust-toolchain.toml``.

Continuous integration
----------------------

``ci.yml`` runs on every branch push, every pull request, and on demand. It
has three independent jobs:

.. list-table::
   :header-rows: 1
   :widths: 20 80

   * - Job
     - What it runs
   * - Format
     - ``cargo fmt --all --check``.
   * - Test and lint
     - ``cargo test --locked --workspace`` and
       ``cargo clippy --locked --workspace --all-targets -- -D warnings`` on
       Linux. The job installs the X11, Wayland, ALSA, and udev development
       packages needed to link Bevy.
   * - Handbook
     - The strict Sphinx build from :doc:`../documentation`, with warnings
       treated as errors.

Runs on the same branch cancel older runs. Cargo dependencies and build
artifacts are cached with a single shared key per job; only runs on ``master``
write the cache, so pull requests reuse the default branch's cache instead of
creating a copy for every branch. The Sphinx build needs network access for
Kroki diagrams, and the Python packages are cached by
``actions/setup-python``.

Release
-------

``release.yml`` is started manually from **Actions → Release → Run workflow**.
It takes two inputs:

.. list-table::
   :header-rows: 1
   :widths: 20 80

   * - Input
     - Meaning
   * - ``version``
     - Required. ``0.2.0`` or ``0.2.0-rc.1``; a leading ``v`` is accepted.
   * - ``prerelease``
     - Marks the GitHub release as a pre-release.

The workflow builds and publishes:

.. list-table::
   :header-rows: 1
   :widths: 28 72

   * - Asset
     - Contents
   * - ``rts-linux-x86_64-<tag>.tar.gz``
     - ``rts``, ``rts-server``, and ``assets.pack``. Built on Ubuntu 22.04
       for the widest glibc compatibility.
   * - ``rts-windows-x86_64-<tag>.zip``
     - ``rts.exe``, ``rts-server.exe``, and ``assets.pack``.
   * - ``rts-android-<tag>.apk``
     - Release APK signed with the project's persistent Android signing key.
   * - ``CHANGELOG.md`` and ``SHA256SUMS``
     - Generated release notes and checksums for every other asset.

On Linux and Windows, the game opens ``assets.pack`` from the directory
containing the executable, so keep the files together. macOS is outside the
release build matrix.

Android signing
---------------

Set the following repository Actions secrets before running the release
workflow. Use an existing release keystore if its certificate matches the
installed APKs you want to update.

* ``ANDROID_RELEASE_KEYSTORE_BASE64`` holds the base64-encoded keystore.
* ``ANDROID_RELEASE_STORE_PASSWORD`` unlocks the keystore.
* ``ANDROID_RELEASE_KEY_ALIAS`` selects the release key.
* ``ANDROID_RELEASE_KEY_PASSWORD`` unlocks that key.

Set the repository Actions variable ``ANDROID_RELEASE_CERT_SHA256`` to the
release certificate's 64-digit hexadecimal SHA-256 digest. For an existing
signed release APK, copy the signer's certificate digest from
``apksigner verify --print-certs <apk>``. For the first release with a new key,
use the digest of that key's certificate.

Keep a backup of the keystore and retain the same signing key for subsequent
releases. The workflow decodes the keystore, checks access to the signing
key, and checks its certificate digest before starting the platform builds.
CI verifies the APK signature and compares its certificate
to the configured digest before uploading. It removes the temporary keystore
after signing. The workflow uses the release version as
``versionName`` and the workflow run number as the increasing ``versionCode``.
The package ID stays ``cudzinec.rts``. Android preserves saves and replays
when installing a higher-version APK with the same signing certificate over
the existing app. Earlier CI builds used a runner-generated debug key.
If that certificate differs from the release certificate, Android requires
uninstalling the old app before installing the new APK. Uninstalling removes
the old app's private saves and replays.

Versioning and changelogs
-------------------------

The version input becomes the tag ``v<version>``. The ``prepare`` job finds the
newest earlier ``v*`` tag reachable from the current commit, then generates the
changelog from ``previous..HEAD``. Merge commits are skipped, and subjects are
grouped into *Added*, *Fixed*, *Changed*, *Removed*, and *Other* by their
leading verb (including conventional prefixes such as ``feat:`` and ``fix:``).
The first release lists the complete history. The notes are the GitHub release
body, attached as ``CHANGELOG.md``, and include a comparison link.

If the tag already points at the current commit, re-running the workflow
refreshes the release's assets and notes. A tag that points at a different
commit is rejected before any build starts.

Caching
-------

Every Rust job restores Cargo's registry and target directory with
``Swatinem/rust-cache``. Cache keys are shared per workload (native CI and one
key per release platform) rather than per run, and nightly Rust versions are
part of the key, so a toolchain update starts a fresh cache.
``gradle/actions/setup-gradle`` caches the Gradle user home, and the Android
job caches the SDK platform, build tools, and NDK.

GitHub limits each repository to 10 GB of caches and evicts least recently
used entries. The caches are an acceleration layer: a missing or evicted cache
only makes a run rebuild dependencies.

Local equivalents
-----------------

The commands each job runs are the ones in :doc:`testing`. Run the release
packaging locally with:

.. code-block:: sh

   cargo build --locked --release --workspace
   cargo ndk -t arm64-v8a -t x86_64 -P 31 build -p rts_android --release
   cd android && ./gradlew assembleRelease
