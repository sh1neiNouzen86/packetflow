# Forwarding foundation

Actual pinned smoltcp 0.14.0 Device/RxToken/TxToken implementations use packet-core and bounded raw-IP queues. Capture admission must precede classification. Unsupported packets return their original bytes. Return packets have virtual-interface/reconstructed provenance.

The flow engine, Interface/socket polling and timers, Swift Network.framework callbacks, routing-loop proof, fragmentation/reassembly and physical-iPhone return path remain pending. Fragmented packets receive explicit unsupported status until reassembly exists. ICMP is rejected before the stack to avoid fabricated remote echo responses. No working internet connectivity is claimed.

Queues reserve a return slot before issuing tokens and leave ingress queued when full. The infallible smoltcp token asserts on lengths above advertised MTU before allocation rather than silently truncating. Six tests exercise the actual trait and limits. See docs/milestones.md for Apple TN3120 and device gates.
