# KIONOV.survey

**Measure an existing building and check the result against the evidence.** Work with photos, video and laser scans in one desktop project. Take a room survey offline, then inspect the same window in plan, elevation, 3D and the measurement log.

[Product and film](https://kionov.com/en/survey/) · [Downloads and SHA-256 checksums](https://github.com/KION-OV/survey/releases) · [German manual](../README.md) · [Building from source](../docs/Entwicklung.md)

![Window F120 in the synthetic workshop building, selected in plan, elevation, 3D and the model table](../docs/Modellarbeitsplatz.png)

## Which version is this?

The [0.2.0 release](https://github.com/KION-OV/survey/releases/tag/v0.2.0) has a German desktop interface. The source on `main` is the 0.3.0 development version. Choose German, Italian or English in the File menu or start with `--lang en`. The current source adds HEIC, PLY and LAZ input, measured room outlines, sloped roof proposals and separate IFC4 exports for detailed components.

## Try the included building

1. Download the package for your system. Extract the entire archive or install the Ubuntu package. The steps below use the German menu names.
2. Select **Ohne KI** to work locally, then open **Atelierhaus**. Search for **F120** with **Ctrl+K**. Press **Enter** to select the window on the first floor above ground.
3. Choose **Drei Ansichten** and **Tabelle**. The window is 1.52 m wide and 1.46 m high. Its sill is 0.84 m above the floor. These are synthetic model values. The measurement log keeps them open until you supply independent evidence.
4. Save your own draft and reopen it. The original example stays available.

The included examples run without an account, AI service or Python. Media processing, scan registration and IFC use [optional local tools](../docs/Werkzeuge.md). Review project context and attachments before sending a request to an external AI service.

## In the field

Extract the mobile ZIP and open **Aufmass.html** in a compatible browser. Test local storage, file access and restoring an encrypted backup on your device before fieldwork. Transfer the `.kaufnahme` file yourself. Keep the originals and protect the extracted files on your desktop.

In the 0.3.0 source, select an existing PLAN window and save a `survey.retake.json` request for the active survey location. You can include a camera position and a sketch showing which window to measure. Open the request on your phone, measure the sill from the finished floor and record an independent check. Bring the updated encrypted file back to SURVEY and review the two readings, their uncertainty and their sources before changing the sill.

[Offline capture](../Mobil/Lesen.md) · [Import and remeasurement](../docs/Bestandsaufnahme.md) · [Registration and checks](../docs/Aufmass.md) · [Measurement log](../docs/Messbuch.md)

The [measurement workflow](../docs/Bestandsaufnahme.md) keeps camera calibration, marked pixels, independent checks and unresolved surfaces separate. Use the storey checklist to revisit a specific area. See the [synthetic and real data comparisons](../docs/Entwicklung.md) for measured limits. The Android emulator and iOS simulator checks cover local storage and encrypted handoff. Test camera access and file handling on your actual device.

## Working with PLAN

SURVEY opens the source model read-only. Proposed changes are tied to the project, model revision and source evidence. Review the [handoff and import receipt](../docs/Planrueckgabe.md) separately. Exporting a proposal alone leaves the PLAN import unconfirmed. The receipt workflow was checked with [this PLAN source revision](https://github.com/KION-OV/KIONOV.plan/commit/ffb6326c78a1ed29768228820cd298f5431a3085). The 0.9.9 preview predates receipt support.

## Platforms and source

Windows x64 is unsigned. Linux packages target Ubuntu 24.04 x86-64. The Apple Silicon build is a technical preview with an ad hoc signature and no notarization. Gatekeeper may block it. See the [release notes](https://github.com/KION-OV/survey/releases) before installing.

Build with a stable Rust toolchain, a C compiler and `cargo build --locked`. The shared 3D module and the mobile source are included. Run `cargo test --locked` for the synthetic tests. Report issues with anonymized examples only.

[GNU AGPL v3](../LICENSE) · [Third-party notices](../docs/Entwicklung.md#herkunft) · [Mobile source](../Mobil/Herkunft.md)
