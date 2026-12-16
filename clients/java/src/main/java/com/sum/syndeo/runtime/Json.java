package com.sum.syndeo.runtime;

import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Function;
import tools.jackson.core.JacksonException;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;
import tools.jackson.databind.node.ArrayNode;
import tools.jackson.databind.node.ObjectNode;

/**
 * JSON through Jackson's tree model, and the checks this client makes of what it reads. Each body
 * is mapped field by field, as {@code model.rs} names them; no reflection and no naming strategy,
 * so nothing inside a {@code detail} is renamed. Unknown fields in answers are ignored, so a newer
 * runtime's additions do not break this client.
 */
final class Json {
    private Json() {}

    static final ObjectMapper MAPPER = JsonMapper.builder().build();

    /** A field was missing or of the wrong kind. */
    static final class Bad extends RuntimeException {
        private static final long serialVersionUID = 1L;

        Bad(String message) {
            super(message);
        }
    }

    static ObjectNode object() {
        return MAPPER.createObjectNode();
    }

    static ArrayNode array() {
        return MAPPER.createArrayNode();
    }

    static byte[] bytes(JsonNode node) {
        return MAPPER.writeValueAsBytes(node);
    }

    /** A whole document; {@link Bad} if it is not JSON. */
    static JsonNode parse(byte[] body) {
        if (body.length == 0) {
            throw new Bad("an empty body");
        }
        try {
            JsonNode node = MAPPER.readTree(body);
            if (node == null || node.isMissingNode()) {
                throw new Bad("an empty body");
            }
            return node;
        } catch (JacksonException e) {
            throw new Bad("not JSON: " + e.getOriginalMessage());
        }
    }

    /** {@code node[name]}, which must be present and not null. */
    static JsonNode field(JsonNode node, String name) {
        JsonNode v = optField(node, name);
        if (v == null) {
            throw new Bad("no " + name);
        }
        return v;
    }

    /** {@code node[name]}, or null if absent or null. */
    static JsonNode optField(JsonNode node, String name) {
        if (node == null || !node.isObject()) {
            throw new Bad("not an object where " + name + " was expected");
        }
        JsonNode v = node.get(name);
        return v == null || v.isNull() ? null : v;
    }

    static JsonNode obj(JsonNode node, String name) {
        JsonNode v = field(node, name);
        if (!v.isObject()) {
            throw new Bad(name + " is not an object");
        }
        return v;
    }

    static JsonNode optObj(JsonNode node, String name) {
        JsonNode v = optField(node, name);
        if (v != null && !v.isObject()) {
            throw new Bad(name + " is not an object");
        }
        return v;
    }

    static String str(JsonNode node, String name) {
        return asStr(field(node, name), name);
    }

    static String optStr(JsonNode node, String name) {
        JsonNode v = optField(node, name);
        return v == null ? null : asStr(v, name);
    }

    static String asStr(JsonNode v, String what) {
        if (!v.isString()) {
            throw new Bad(what + " is not a string");
        }
        return v.stringValue();
    }

    /** A whole number from 0 up. */
    static long u64(JsonNode node, String name) {
        return asU64(field(node, name), name);
    }

    static Long optU64(JsonNode node, String name) {
        JsonNode v = optField(node, name);
        return v == null ? null : asU64(v, name);
    }

    static long asU64(JsonNode v, String what) {
        if (!v.isIntegralNumber() || !v.canConvertToLong() || v.longValue() < 0) {
            throw new Bad(what + " is not a whole number from 0 to 2^63 - 1");
        }
        return v.longValue();
    }

    static int u32(JsonNode node, String name) {
        long v = u64(node, name);
        if (v > Integer.MAX_VALUE) {
            throw new Bad(name + " is larger than this client handles");
        }
        return (int) v;
    }

    static Integer optU32(JsonNode node, String name) {
        return optField(node, name) == null ? null : u32(node, name);
    }

    static double num(JsonNode node, String name) {
        JsonNode v = field(node, name);
        if (!v.isNumber()) {
            throw new Bad(name + " is not a number");
        }
        return v.doubleValue();
    }

    static boolean bool(JsonNode node, String name) {
        JsonNode v = field(node, name);
        if (!v.isBoolean()) {
            throw new Bad(name + " is not true or false");
        }
        return v.booleanValue();
    }

    static boolean optBool(JsonNode node, String name, boolean absent) {
        return optField(node, name) == null ? absent : bool(node, name);
    }

    static <T> List<T> list(JsonNode node, String name, Function<JsonNode, T> each) {
        JsonNode v = field(node, name);
        if (!v.isArray()) {
            throw new Bad(name + " is not a list");
        }
        List<T> out = new ArrayList<>(v.size());
        for (int i = 0; i < v.size(); i++) {
            out.add(each.apply(v.get(i)));
        }
        return Collections.unmodifiableList(out);
    }

    static List<String> strings(JsonNode node, String name) {
        return list(node, name, v -> asStr(v, name + " item"));
    }

    static List<String> optStrings(JsonNode node, String name) {
        return optField(node, name) == null ? null : strings(node, name);
    }

    static ArrayNode stringArray(List<String> values) {
        ArrayNode a = array();
        for (String s : values) {
            a.add(s);
        }
        return a;
    }

    /** Any JSON value as plain Java: maps, lists, strings, longs, doubles, booleans and null. */
    static Object plain(JsonNode v) {
        if (v == null || v.isNull() || v.isMissingNode()) {
            return null;
        }
        if (v.isBoolean()) {
            return v.booleanValue();
        }
        if (v.isIntegralNumber() && v.canConvertToLong()) {
            return v.longValue();
        }
        if (v.isNumber()) {
            return v.doubleValue();
        }
        if (v.isString()) {
            return v.stringValue();
        }
        if (v.isArray()) {
            List<Object> out = new ArrayList<>(v.size());
            for (int i = 0; i < v.size(); i++) {
                out.add(plain(v.get(i)));
            }
            return Collections.unmodifiableList(out);
        }
        Map<String, Object> out = new LinkedHashMap<>();
        for (Map.Entry<String, JsonNode> e : v.properties()) {
            out.put(e.getKey(), plain(e.getValue()));
        }
        return Collections.unmodifiableMap(out);
    }
}
