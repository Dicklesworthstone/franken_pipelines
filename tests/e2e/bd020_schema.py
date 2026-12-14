"""Evaluate the Draft 2020-12 vocabulary shared by FMT-ENV-1 and FMT-TESTLOG-1."""

from decimal import Decimal
import json
import re


class InvalidFrame(ValueError):
    """A well-formed JSON instance that fails a schema assertion."""


def unique_keys(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate JSON key: {key}")
        result[key] = value
    return result


def invalid_constant(value):
    raise ValueError(f"not a JSON number: {value}")


def load_json(raw):
    return json.loads(raw.decode("utf-8"), object_pairs_hook=unique_keys,
                      parse_float=Decimal, parse_constant=invalid_constant)


def load_frame(raw):
    if not raw.endswith(b"\n") or b"\n" in raw[:-1] or b"\r" in raw:
        raise ValueError("fixture must be exactly one LF-terminated frame")
    return load_json(raw[:-1])


def is_number(value):
    return type(value) in (int, Decimal)


TYPE_CHECK = {
    "object": lambda value: isinstance(value, dict),
    "array": lambda value: isinstance(value, list),
    "string": lambda value: isinstance(value, str),
    "boolean": lambda value: isinstance(value, bool),
    "null": lambda value: value is None,
    "integer": lambda value: type(value) is int or (
        isinstance(value, Decimal) and value == value.to_integral_value()
    ),
    "number": is_number,
}
SUPPORTED = {
    "$schema", "$id", "$defs", "$ref", "title", "description",
    "type", "const", "enum", "pattern", "minLength", "maxLength", "minimum", "maximum", "maxProperties",
    "properties", "required", "additionalProperties", "items",
    "allOf", "anyOf", "oneOf", "not", "if", "then", "else",
}


def equal(left, right):
    if type(left) is not type(right):
        return is_number(left) and is_number(right) and left == right
    if isinstance(left, dict):
        return left.keys() == right.keys() and all(equal(left[k], right[k]) for k in left)
    if isinstance(left, list):
        return len(left) == len(right) and all(equal(a, b) for a, b in zip(left, right))
    return left == right


class FrameSchema:
    def __init__(self, schema):
        self.schema = schema
        if schema.get("$schema") != "https://json-schema.org/draft/2020-12/schema":
            raise ValueError("unexpected frame schema dialect")
        self.check_vocabulary(schema)

    def resolve(self, ref):
        # Both schemas use simple local definitions, including camelCase names.
        if not re.fullmatch(r"#/\$defs/[A-Za-z_][A-Za-z_0-9]*", ref):
            raise ValueError(f"unsupported schema reference: {ref}")
        return self.schema["$defs"][ref.rsplit("/", 1)[1]]

    def check_vocabulary(self, schema):
        if isinstance(schema, bool):
            return
        if not isinstance(schema, dict) or schema.keys() - SUPPORTED:
            raise ValueError(f"unsupported schema vocabulary: {schema}")
        if "$ref" in schema:
            self.resolve(schema["$ref"])
        if "pattern" in schema:
            re.compile(schema["pattern"], flags=re.ASCII)
        for keyword in ("$defs", "properties"):
            for child in schema.get(keyword, {}).values():
                self.check_vocabulary(child)
        for keyword in ("allOf", "anyOf", "oneOf"):
            for child in schema.get(keyword, []):
                self.check_vocabulary(child)
        for keyword in ("items", "additionalProperties", "not", "if", "then", "else"):
            if keyword in schema:
                self.check_vocabulary(schema[keyword])

    def validate(self, instance):
        self.visit(instance, self.schema, "$")

    def matches(self, value, schema, path):
        try:
            self.visit(value, schema, path)
        except InvalidFrame:
            return False
        return True

    def visit(self, value, schema, path):
        def require(test, keyword):
            if not test:
                raise InvalidFrame(f"{path}: {keyword}")

        if isinstance(schema, bool):
            require(schema, "false schema")
            return
        if "$ref" in schema:
            self.visit(value, self.resolve(schema["$ref"]), path)
        if "type" in schema:
            types = schema["type"]
            if isinstance(types, str):
                types = [types]
            require(any(TYPE_CHECK[kind](value) for kind in types), "type")
        if "const" in schema:
            require(equal(value, schema["const"]), "const")
        if "enum" in schema:
            require(any(equal(value, item) for item in schema["enum"]), "enum")
        if isinstance(value, str):
            require(len(value) >= schema.get("minLength", 0), "minLength")
            require(len(value) <= schema.get("maxLength", len(value)), "maxLength")
            if "pattern" in schema:
                require(re.search(schema["pattern"], value, flags=re.ASCII), "pattern")
        if is_number(value) and "minimum" in schema:
            require(value >= schema["minimum"], "minimum")
        if is_number(value) and "maximum" in schema:
            require(value <= schema["maximum"], "maximum")
        if isinstance(value, list) and "items" in schema:
            for index, child in enumerate(value):
                self.visit(child, schema["items"], f"{path}[{index}]")
        if isinstance(value, dict):
            require(len(value) <= schema.get("maxProperties", len(value)), "maxProperties")
            require(set(schema.get("required", [])) <= value.keys(), "required")
            properties = schema.get("properties", {})
            for key, child in value.items():
                subschema = properties.get(key, schema.get("additionalProperties", True))
                self.visit(child, subschema, f"{path}.{key}")
        for child in schema.get("allOf", []):
            self.visit(value, child, path)
        if "anyOf" in schema:
            require(any(self.matches(value, child, path) for child in schema["anyOf"]), "anyOf")
        if "oneOf" in schema:
            require(sum(self.matches(value, child, path) for child in schema["oneOf"]) == 1, "oneOf")
        if "not" in schema:
            require(not self.matches(value, schema["not"], path), "not")
        if "if" in schema:
            branch = "then" if self.matches(value, schema["if"], path) else "else"
            self.visit(value, schema.get(branch, True), path)


class EnvelopeSchema(FrameSchema):
    """FMT-ENV-1 entry point used by the envelope probe."""
