"""Compare a LaTeX draft against local PDF sources using TF-IDF cosine similarity."""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

import pymupdf
from sklearn.feature_extraction.text import TfidfVectorizer
from sklearn.metrics.pairwise import cosine_similarity


def load_tex_recursive(path: Path, seen: set[Path] | None = None) -> str:
    """Read a .tex file and recursively inline any local \\input/\\include files."""
    resolved = path.resolve()
    if seen is None:
        seen = set()
    if resolved in seen or not resolved.is_file():
        return ""
    seen.add(resolved)
    text = resolved.read_text(encoding="utf-8", errors="replace")

    def _replace(match: re.Match[str]) -> str:
        rel = match.group(1).strip()
        candidate = resolved.parent / rel
        if not candidate.suffix:
            candidate = candidate.with_suffix(".tex")
        return load_tex_recursive(candidate, seen)

    return re.sub(r"\\(?:input|include)\{([^}]+)\}", _replace, text)


def strip_latex(tex: str) -> str:
    """Strip LaTeX preamble, comments, environments, and commands while keeping prose."""
    if "\\begin{document}" in tex:
        tex = tex.split("\\begin{document}", 1)[1]
    tex = re.sub(r"(?<!\\)%.*", "", tex)
    tex = re.sub(r"\\(cite|ref|label|begin|end)\{[^}]*\}", " ", tex)
    tex = re.sub(r"\\[a-zA-Z]+\*?", " ", tex)
    tex = tex.replace("{", " ").replace("}", " ")
    return re.sub(r"\s+", " ", tex).strip()


def split_sentences(text: str) -> list[str]:
    """Split text into sentences of at least 8 words."""
    return [s.strip() for s in re.split(r"(?<=[.!?])\s+", text) if len(s.split()) >= 8]


def load_corpus_sentences(dirs: list[Path]) -> list[tuple[str, int, str]]:
    """Extract sentences from all PDFs under the provided directories."""
    records: list[tuple[str, int, str]] = []
    for d in dirs:
        for pdf in sorted(d.rglob("*.pdf")):
            with pymupdf.open(pdf) as doc:
                for page_idx, page in enumerate(doc, start=1):
                    raw = page.get_text("text")
                    # Rejoin words split across PDF line-wrap hyphens.
                    cleaned = re.sub(r"-\s*\n\s*", "", raw)
                    cleaned = re.sub(r"\s+", " ", cleaned).strip()
                    for sent in split_sentences(cleaned):
                        records.append((pdf.name, page_idx, sent))
    return records


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("draft", type=Path, help="Path to draft .tex file")
    parser.add_argument("source_dirs", nargs="+", type=Path, help="Directories containing source PDFs")
    parser.add_argument("--threshold", type=float, default=0.45, help="Cosine similarity threshold (default: 0.45)")
    args = parser.parse_args(argv)

    if not args.draft.is_file():
        print(f"Error: draft file not found: {args.draft}", file=sys.stderr)
        return 2

    draft_text = strip_latex(load_tex_recursive(args.draft))
    draft_sents = split_sentences(draft_text)
    if not draft_sents:
        print("No draft sentences (>= 8 words) found.", file=sys.stderr)
        return 0

    corpus = load_corpus_sentences(args.source_dirs)
    if not corpus:
        print("No source PDF sentences (>= 8 words) found.", file=sys.stderr)
        return 0

    vec = TfidfVectorizer(ngram_range=(1, 3), stop_words="english")
    corpus_mat = vec.fit_transform([c[2] for c in corpus])
    draft_mat = vec.transform(draft_sents)
    sims = cosine_similarity(draft_mat, corpus_mat)

    matches = 0
    for i, row in enumerate(sims):
        best_idx = int(row.argmax())
        score = float(row[best_idx])
        if score >= args.threshold:
            matches += 1
            src_file, page, src_sent = corpus[best_idx]
            print(f"[{score:.2f}] DRAFT: {draft_sents[i]}\n       MATCH ({src_file} p.{page}): {src_sent}\n")

    print(f"Checked {len(draft_sents)} draft sentences against {len(corpus)} corpus sentences; {matches} matches >= {args.threshold:.2f}.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
