# PacketFlow engineering contract

Preserve the selected architecture in docs/architecture.md. NSH (compiled Rust, UIKit backend) on Feed; GPUI on Host; Rune only on Host. No framework substitution without a reproduced blocker. A headless diagnostic is not the Host application UI.

Copy raw packets to bounded capture admission before parsing. Keep forwarding responsive when recording falls behind; count capture losses and retain gaps. Preserve unknown IP traffic. Never invent remote ICMP echo responses. Mark virtual-interface and reconstructed provenance honestly.

Use h1 and the h1-orchestrator skill for agent lifecycle, ownership, messages and recovery. Do not create scripts that provision agent sessions or worktrees. Each writer owns disjoint paths, recorded in the battleplan. The primary engineer integrates and commits. No worker may stage, commit, push, modify another worker's paths, or change Cargo.lock. Coordinate interface changes through the primary engineer.

Run cargo fmt, workspace tests and clippy before publishing an integrated milestone. Push verified milestones to public origin/main without further confirmation; this is explicitly authorized. Never commit secrets, real captures, private payloads or runtime transcripts. All work and artifacts go under ~/Projects.

Report test evidence separately from unverified Apple/device behavior. Physical iPhone forwarding is the first release gate. Do not build the full UI or advertise production capture before it passes.
