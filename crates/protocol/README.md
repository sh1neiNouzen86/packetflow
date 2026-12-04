# Protocol foundation

Protocol v1 has bounded Serde metadata envelopes and typed HELLO, START_CAPTURE, STOP_CAPTURE, PACKET_BATCH, SESSION_METADATA, CAPTURE_COMPLETE, EXPORT_REQUEST, ACK and ERROR messages. Parsing rejects unknown fields, unsupported versions and oversized metadata. It does not authenticate a peer or grant capture permission, and no app handles capture-control requests yet.

M4 must implement Bonjour, QR fingerprint and single-use secret, pinned TLS 1.3, HTTPS completed files, WebSocket control/batches, explicit grants, raw binary envelope, monotonic sequences, bounded queues, retry, gap detection and completed-file reconciliation. The PacketBatch metadata descriptor is not a binary codec. These schemas are a reviewable foundation, not a shipped connection protocol or a security guarantee.
