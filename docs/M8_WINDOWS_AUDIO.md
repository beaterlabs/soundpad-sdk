# Windows audio qualification decision

**Deferred on this PC, 2026-12-14 UTC.** No purchase, driver installation, Windows audio reconfiguration or reboot. No operator action is due. Keep the [resource stop](M8_LIVE.md#passive-follow-up-after-load) and all live audio restrictions in force. The [previous A+B proposal](https://github.com/beaterlabs/soundpad-sdk/blob/1743b29b33c57dca3751217d99f23842b9f7f389/docs/M8_WINDOWS_AUDIO.md) is historical. It was never executed and has been declined.

## Can supervision alone cover playback?

A person could observe a UI transition or hear an intended clip in an ordinary playback session. That would leave the other line unobserved. Even a speaker-only request needs independent evidence of silence on the microphone line. A mistaken route could expose audio before a person can react. [Leppsoft's manual](https://www.leppsoft.com/soundpad/en/help/manual/complete/) describes microphone injection even when the microphone is muted, and previous and next track operations can inherit a prior route. Closing calls or lowering volume cannot demonstrate isolation.

The [previous read-only inventory](M8_LIVE.md#windows-audio-readiness) found a headset and digital render path, plus two physical microphone paths. It did not establish a silent destination, an independently observable microphone injection path or protection against fallback. An unused digital output would still need independent proof of the actual receiver state and both signals. Disconnecting only a headset can leave another route available. No hardware or software configuration was changed or tested for playback. No repeated endpoint probe was needed.

## Alternatives considered

| Option | Finding and disposition |
| --- | --- |
| Existing Windows audio stack | [Application loopback](https://learn.microsoft.com/en-us/samples/microsoft/windows-classic-samples/applicationloopbackaudio-sample/) can observe a process's rendered audio. It does not route that signal away from the physical device or measure the processed microphone path. Capture itself needs permission. |
| [AudioRouter](https://audiorouter.org/download.html) | The GPL-3.0 project offers app routing. Its documentation still calls for a separate cable driver to feed another application. It cannot supply both isolated endpoints on the unchanged host. |
| [AudioMirror](https://github.com/JannesP/AudioMirror) | MIT-licensed source for a virtual speaker and microphone pair. The author describes an unfinished Windows driver. Installation is excluded and Windows 11 Soundpad interoperability is unverified. |
| [Virtual Audio Cable Lite](https://vac.muzychenko.net/en/download.htm) | The vendor limits the no-cost edition to one cable and private home use unrelated to income. Do not assume this project meets that condition. It also requires a driver. |
| [Single VB-CABLE](https://vb-audio.com/Services/licensing.htm) | Donationware with paid professional licensing. A single cable supplies only one pair and requires installation. No license or driver change is proposed. |

These are project and vendor descriptions, without runtime qualification. No reviewed option supplies two verified, isolated lines on this unchanged host. A specific brand is unnecessary. A pre-existing isolated Windows lab with separately verified speaker and microphone sinks, an independent synthetic source and a bounded two-line observer could reopen the question under a new grant. No automatic switch, retry or routing fallback is permitted.

## Deferred groups

The [individual cases and limits](M8_MUTATIONS.md#isolated-audio-qualification) remain unchanged. Do not solicit a live grant until the resource stop has been reconciled and the required environment exists.

| Group | Forms | Missing evidence |
| --- | --- | --- |
| Levels | I-39, I-40 | Stopped and isolated application, calibrated silence, independent volume and mute readings and verified restoration. |
| Playback | I-01–08, I-42–44, I-55–57 | Both directions measured concurrently, no physical fallback, approved A/B/C-only library, history and timing controls. A periodic signal alone cannot prove seek position. |
| Recorder | I-09, I-10, I-47, I-48 | Synthetic sources only, known default input, private outputs, independently verified five-second cutoff and paired authorized stops. |

Retain separate grants for calibration, each group and restoration. The [offline tests](TESTING.md#windows-lab-controls) check fixture identity, stereo windows and one-use approvals. None opens a stream or qualifies an effect. The historical metadata helper recognizes only the original candidate labels. It cannot certify a different topology. No new hardware, software or changes on this PC are requested.
