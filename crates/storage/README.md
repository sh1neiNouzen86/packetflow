# Session metadata storage

SQLite stores session IDs, ordinary capture paths, origin, lifecycle, times, labels, tags, evidence, capture loss counts, attribution and capture vantage. Packet bytes stay in ordinary files. Migrations are transactional and advance PRAGMA user_version to 3. Older rows keep attribution unknown and vantage Unknown, preserving uncertainty.

Attribution is separate from lifecycle status. New investigation labels are UserLabeled; inferred/verified evidence must validate through packet-core. Vantage records VirtualInterface/Reconstructed separately from whether the source was local, paired or imported. Stored invalid metadata reports explicit errors.

Fixed bound SQL parameters, validated metadata and pagination (up to 100 rows) bound normal requests; this crate never scans capture files. The connection uses a mutex and belongs on background workers. Reopen, migration, input validation, listing, unknown attribution and vantage persistence are tested. Durable capture-file lifecycle and indexes derived from actual packet files are future integration work.
