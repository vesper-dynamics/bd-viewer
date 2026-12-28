# Security

All designated documents are read-only, with bounded decode and final regular
file checks. PDF parsing delegates to local Poppler with a private temporary
copy, sanitized environment and timeout; this is not a full parser sandbox.
Report suspected vulnerabilities privately; do not attach private documents.
