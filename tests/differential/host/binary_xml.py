"""Read selected Android 15 binary XML records, keeping modified UTF-8 opaque."""
from io import BytesIO


def named_records(data, element, parent=None):
    stream = BytesIO(data)
    strings, stack, result = [], [], {}

    def take(n):
        value = stream.read(n)
        if len(value) != n:
            raise ValueError("short input")
        return value

    def size():
        return int.from_bytes(take(2), "big")

    def intern():
        index = size()
        if index != 65535:
            return strings[index]
        text = take(size())
        if len(strings) < 65535:
            strings.append(text)
        return text

    if take(4) != b"ABX\0":
        raise ValueError("expected ABX")
    while stream.tell() < len(data):
        kind, token = divmod(take(1)[0], 16)
        if token in (0, 1) and kind == 1:
            continue
        if token == 2 and kind == 3:
            stack.append((intern(), {}))
        elif token == 3 and kind == 3:
            tag, fields = stack.pop()
            if intern() != tag:
                raise ValueError("unbalanced tags")
            if tag == element and (parent is None or (len(stack) == 1 and stack[0][0] == parent)):
                name = fields[b"name"][1]
                if name in result:
                    raise ValueError("duplicate named record")
                result[name] = fields
        elif token == 15:
            key = intern()
            if kind == 3:
                value = intern()
            elif kind in (2, 4, 5):
                value = take(size())
            else:
                value = take({1: 0, 6: 4, 7: 4, 8: 8, 9: 8, 10: 4, 11: 8, 12: 0, 13: 0}[kind])
            if key in stack[-1][1]:
                raise ValueError("duplicate attribute")
            stack[-1][1][key] = kind, value
        else:
            raise ValueError("unsupported token")
    if stack:
        raise ValueError("incomplete records")
    return result
