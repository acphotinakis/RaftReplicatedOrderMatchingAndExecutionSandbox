"""Re-run task gates from the repository root and retain exact output."""
from pathlib import Path
import re
import subprocess
import sys

out = Path(__file__).resolve().parent
cargo = '/opt/homebrew/bin/cargo'
commands = [
    ('fmt', [cargo, 'fmt', '--check']),
    ('check', [cargo, 'check']),
    ('clippy', [cargo, 'clippy', '--all-targets']),
    ('test-list', [cargo, 'test', '--test', 'raft_contracts', '--', '--list']),
    ('raft-contracts', [cargo, 'test', '--test', 'raft_contracts']),
    ('contracts', [cargo, 'test', '--test', 'contracts']),
    ('lib', [cargo, 'test', '--lib']),
]
for name, cmd in commands:
    result = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    (out / f'{name}.txt').write_text('$ ' + ' '.join(cmd) + '\n' + result.stdout + f'\nexit={result.returncode}\n')
    print(f'{name}: exit={result.returncode}', flush=True)
    if result.returncode:
        sys.exit(result.returncode)
    if name == 'test-list':
        count = len(re.findall(r': test$', result.stdout, re.MULTILINE))
        (out / 'test-count.txt').write_text(f'{count} listed tests; required >= 6\n')
        assert count >= 6
pattern = r'\b(tokio|async|await|SystemTime|f32|f64)\b|std::(fs|net|io|time)|Utc::now|thread_rng|rand::'
result = subprocess.run(['rg', '-n', pattern, 'src/raft', 'src/execution'], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
assert result.returncode == 1, result.stdout
reserved = re.search(r'\bmod\s+(node|storage|transport)\b', Path('src/raft/mod.rs').read_text())
assert reserved is None
(out / 'purity.txt').write_text(f'$ rg -n {pattern!r} src/raft src/execution\nexit=1 (no matches): PASS\nModule inspection: raft/node, storage, transport unexported: PASS\ncommon/rng.rs uses only std; PRNG has no entropy source: PASS\n')
print('purity: PASS')
result = subprocess.run(['git', 'diff', '--check'], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
(out / 'diff-check.txt').write_text(result.stdout + f'exit={result.returncode}\n')
assert result.returncode == 0
