# Contributing

Thank you for helping to make ACL better.

**Report a wrong result.** Open an issue with three parts: the source text, the rewrite, and what you expected the checker to say. A missed change and a false alarm are both useful. Share only text that you are allowed to share.

**Suggest a change to the guide.** Say what a writer or a reader got wrong, and how the change prevents it. Keep the core instruction short.

**Change the code.**
1. Add a test case to `tests/test_checker.py` first.
2. Change `checker/acl_check.py` and `checker/acl_check.rs` so that both print the same lines.
3. Copy both files into section 10 of `docs/ACL-GUIDE.md`.
4. Run `python3 -m unittest discover tests`.

By contributing, you agree that your contribution is licensed under the same terms as this repository: MIT for code, CC BY 4.0 for text.
