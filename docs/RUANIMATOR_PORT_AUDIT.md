# RuANIMATOR v1.1.2: port audit

Status: audit and migration baseline only. No claim of a working port. No automatic merge.

## Pinned source and target

- Source: GoyDevv/Rustudio-Android tag v1.1.2, annotated tag object e3f976215f12a00779f1a3131881f7a92b5d817b, commit 7f43aa0f109388d85d7aac0f22bede250b610a3b. Earlier reference 664f911 was not this tag and must not be substituted for it.
- Source editor: https://github.com/GoyDevv/Rustudio-Android/blob/v1.1.2/src/anim_editor.rs . Associated integration: src/app.rs, src/studio_ribbon.rs, src/studio_actions.rs, plugin/MCP integration; source rig and mobile input in src/rig.rs, src/touch_gestures.rs and src/touch_input.rs. FBX animation import is a separate plugin function in crates/rustudio-core/src/fbx_anim.rs.
- Target branch initially based on in3zalo-gk/rustudio validation/android-no-update-3aa5ef6 commit 4fc31c4c774378c9957a9eed25914ad09120f52e: official upstream 3aa5ef6 plus its Android CI adjustment. Current official upstream is newer (fddb6faed0a2bec32da6e7a39348a054e4e92a93 at audit), so reconcile upstream on the isolated branch before claiming current compatibility; do not modify main. Earlier partial branch validation/ruanimator-r4-real-port-part-attacher is not the implementation baseline.

## Licenses and notices

Source README and workspace state GPL-3.0-or-later, not MIT, with an optional Discord SDK linking exception. Target README and workspace state GPL-3.0-only. GPLv3 is an available common version for the combination; keep source copyright, notices, modifications and dates, GPLv3 terms and corresponding source when distributing. Preserve separate notices for any copied third-party assets. Do not represent the Android modifications as MIT. No individual ownership or third-party license chain was independently verified. Consult legal counsel for a definitive assessment and distribution obligations.

## Actual origin components and behavior

| Origin | Role and evidence | Target adaptation |
| --- | --- | --- |
| src/anim_editor.rs:184-307 | AnimEditorState: rig/clip, playback, FPS, snap, pose selection, clipboard, markers, history, camera/VFX tracks | New independent state, no shared Animation Editor state |
| src/anim_editor.rs:473-715 | Rig and clip discovery; Motor6D and AnimationConstraint; KeyframeSequence and CurveAnimation | Adapt to WeakDom refs and host Document; validate hierarchy |
| src/anim_editor.rs:1347-1995 | Float/rotation/marker curve decoding; read and evaluate poses and easing | Preserve exact data conversion and easing, regression fixtures |
| src/anim_editor.rs:2228-2488 | Playback, loop/ping-pong; clip retime and reverse | Independent clock and original semantics; make testable without UI |
| src/anim_editor.rs:3543-3788 | Editor undo/redo snapshots, maximum 64 | Isolate editor history and reconcile document-wide history |
| src/anim_editor.rs:3935-4197 | Apply/restore preview, camera/VFX | Adapt original transforms to target preview engine and restore on close/document change |
| src/anim_editor.rs:4480-4600, 5100-5106 | Publish .rbxm, Roblox asset import and save-selection | Integrate target account/network/session and file dialogs without changing formats |
| src/anim_editor.rs:5612+, 6555+, 7771+ | Clip/graph editor UI, narrow-screen toolbar | Adapt egui context and dock hosting; preserve workflow and make touch usable |
| src/anim_editor.rs:9174-9374 | Camera/VFX tracks and preview | Determine persistence semantics and migrate with tests |
| src/rig.rs:1146-1225 | Rig tree, joints and accessories; Motor6D, Weld, ManualWeld and AnimationConstraint | Adapt to target rig/document; preserve reference and joint identity |
| src/touch_gestures.rs, src/touch_input.rs | General mobile tap, long press, pan, pinch, rotate and swipe | Map explicitly to timeline, pose and camera; original source reviewed does not establish a dedicated timeline gesture handler |
| crates/rustudio-core/src/fbx_anim.rs | Binary FBX 7.x plugin import, not evidence of FBX export | Audit target existing plugin path separately |

The source has a substantial animation editor, not merely Part Attacher. Detection includes Humanoid, AnimationController, Animator, Motor6D and AnimationConstraint. Rig code additionally handles welds/accessories. Playback, timeline, graph, clipboard, pose editing, easing, history and preview are present in source; their port and behavior are not yet verified. Clip export is explicitly .rbxm and publication uses Roblox Cloud; no Luau animation export or generic FBX export was established. Do not claim absent or present features beyond reviewed code. Track support for Size/Transparency/Color and exact touch interaction require further line-by-line verification.

## Destination APIs and mismatches

- src/plugin_host/native.rs defines NativePlugin, NativePluginEntry, NativeHostCtx and NativeWidgetSpec. Register a separately named native plugin and widget; render in the existing egui docking host. Verify registration at actual initialization, not only metadata.
- crates/rustudio-core/src/doc.rs Document wraps WeakDom; Instances are identified by rbx_dom_weak Ref. The original monolithic app calls many app-owned methods and accesses egui app state, preview, files, network and rig directly; adapters are required, not a literal uncompiled copy.
- Target animation editor lives in src/anim_editor/{host,state,rig,serialization,playback,...}. Its existing plugin and state must remain intact; shared low-level document/rig utilities may be reused only after behavior comparison. A second plugin must own timeline, playback, selections, history and preview and must not dispatch to the official editor UI.
- Target rig discovers BaseParts through doc::is_a and traverses the native document. Source and target rig representations and pose transforms must be compared using fixtures before adaptation. Preview mutations must restore reliably when closed, unloaded or documents switch.
- Target serialization reads/writes KeyframeSequence and stores clips within the document; editor settings/autosave are separate. Compare original CurveAnimation data, easing/markers, clip storage, .rbxm bytes, camera/VFX behavior and reference identity; preserve real formats, not invented compatibility.
- Target egui/eframe and other crate versions, source app APIs, Roblox session and filesystem/dialog behavior, native vs wasm and Android gesture constraints need exact dependency/API reconciliation. Do not access private Roblox data without explicit authorization.

## Known prior build failure

The prior validation branch at 622dfda has a RuAnimatorPlugin struct with fields but its factory constructs the name as a unit value; this is invalid and must be instantiated with Default or explicit fields if that implementation is reused. The new baseline does not contain that file. Android runs 48664670809 and 48664850294 failed; their exact compile log must be examined before describing a fix. Those runs are not evidence about this new branch.

## Acceptance and risks

No source functionality has yet been integrated or tested on this branch. Required validation: cargo check, unit and integration tests, plugin registration and open/close, keyframe create/edit/delete and timeline, interpolation/rig preview/playback, export/import and persistence round trips against original fixtures, Android arm64 build plus real startup and touch interaction on a device. A green build alone proves neither original parity nor functional touch. Major risks include monolithic app coupling, stale upstream, accidental shared editor state, corrupting documents or failing to restore preview, mobile gesture conflicts, missing original formats, licensed assets and inability to run on the target phone. Document all untested items and keep PR draft until evidence supports completion.
