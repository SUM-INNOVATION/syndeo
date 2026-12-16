package com.sum.syndeo.runtime;

/**
 * Server-sent events, as the WHATWG specification parses them: {@code data} lines gather until a
 * blank line dispatches them; comments ({@code :}) and other fields are skipped.
 */
final class EventParser {
    private final StringBuilder data = new StringBuilder();
    private boolean any;

    /** One line, without its end; the event's data when the line ends one, else null. */
    String feed(String line) {
        if (line.isEmpty()) {
            if (!any) {
                return null;
            }
            String out = data.toString();
            data.setLength(0);
            any = false;
            return out;
        }
        if (line.charAt(0) == ':') {
            return null;
        }
        String field;
        String value;
        int colon = line.indexOf(':');
        if (colon >= 0) {
            field = line.substring(0, colon);
            value = line.substring(colon + 1);
            if (value.startsWith(" ")) {
                value = value.substring(1);
            }
        } else {
            field = line;
            value = "";
        }
        if (field.equals("data")) {
            if (any) {
                data.append('\n');
            }
            data.append(value);
            any = true;
        }
        return null;
    }
}
