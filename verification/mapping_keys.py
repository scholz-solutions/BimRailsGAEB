"""Python keys may be distinct even when their Rust strings coincide."""

from unittest import TestCase


class IdentityKey(str):
    __hash__ = object.__hash__

    def __eq__(self, other):
        return self is other


def reject_keys(operation, key, left, right):
    ambiguous = {IdentityKey(key): left, IdentityKey(key): right}
    assert len(ambiguous) == 2
    check = TestCase()
    check.assertRaisesRegex(ValueError, "duplicate key", operation, ambiguous)
    check.assertRaises(TypeError, operation, {None: left})
    check.assertRaises(TypeError, operation, {key: None})
    check.assertRaises(TypeError, operation, [])
