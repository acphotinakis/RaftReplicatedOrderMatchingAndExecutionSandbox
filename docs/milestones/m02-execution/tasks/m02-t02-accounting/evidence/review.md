# Independent review history

The read-only raft-reviewer initially returned NEEDS REVISION: rejected committed
commands did not advance the applied index, allowing reuse of a log position;
coverage lacked multi-fill and both external-side conservation cases. The
implementer added an applied cursor advancing on deterministic rejections while
preserving economic state, plus index reuse/next-index, multi-fill and external
bid/ask conservation fixtures. The reviewer re-reviewed and returned READY;
eight accounting tests passed. Session mutation and digests remain m02-t03.
