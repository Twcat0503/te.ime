#include "catalog_model.h"

#include <stdio.h>
#include <string.h>

/* The only pages the window opens for a new version, whatever the reply says. */
#define RELEASE_PAGES "https://github.com/Twcat0503/te.ime/releases/"

static void copy_str(char *dst, size_t cap, const char *src) {
    if (dst == NULL || cap == 0)
        return;
    if (src == NULL) {
        dst[0] = '\0';
        return;
    }
    snprintf(dst, cap, "%s", src);
}

static void append_str(char *dst, size_t cap, const char *src) {
    if (dst == NULL || cap == 0 || src == NULL)
        return;
    size_t used = strlen(dst);
    if (used < cap - 1)
        snprintf(dst + used, cap - used, "%s", src);
}

static const char *skip_ws(const char *p) {
    while (p != NULL && (*p == ' ' || *p == '\t' || *p == '\r' || *p == '\n'))
        p++;
    return p;
}

static int hex_val(char ch) {
    if (ch >= '0' && ch <= '9')
        return ch - '0';
    if (ch >= 'a' && ch <= 'f')
        return ch - 'a' + 10;
    if (ch >= 'A' && ch <= 'F')
        return ch - 'A' + 10;
    return -1;
}

static bool parse_u16_hex(const char *p, uint32_t *out) {
    uint32_t v = 0;
    for (int i = 0; i < 4; i++) {
        int d = hex_val(p[i]);
        if (d < 0)
            return false;
        v = (v << 4) | (uint32_t)d;
    }
    *out = v;
    return true;
}

/* Fixed-size fields: once a character does not fit, the field ends before it, so GTK never
 * gets half of a multi-byte character, and nothing shorter is appended after the gap. */
typedef struct {
    char *buf;
    size_t cap;
    size_t pos;
    bool full;
} StrOut;

static void out_bytes(StrOut *o, const char *bytes, size_t n) {
    if (o->buf == NULL || o->cap == 0 || o->full)
        return;
    if (o->pos + n >= o->cap) {
        o->full = true;
        return;
    }
    memcpy(o->buf + o->pos, bytes, n);
    o->pos += n;
}

static size_t utf8_len(unsigned char lead) {
    if (lead < 0x80u)
        return 1;
    if ((lead & 0xE0u) == 0xC0u)
        return 2;
    if ((lead & 0xF0u) == 0xE0u)
        return 3;
    if ((lead & 0xF8u) == 0xF0u)
        return 4;
    return 0;
}

static void push_utf8(StrOut *o, uint32_t cp) {
    char tmp[4];
    size_t n = 0;
    if (cp >= 0xD800u && cp <= 0xDFFFu)
        cp = 0xFFFDu; /* a lone surrogate is not a character */
    if (cp <= 0x7Fu) {
        tmp[0] = (char)cp;
        n = 1;
    } else if (cp <= 0x7FFu) {
        tmp[0] = (char)(0xC0u | (cp >> 6));
        tmp[1] = (char)(0x80u | (cp & 0x3Fu));
        n = 2;
    } else if (cp <= 0xFFFFu) {
        tmp[0] = (char)(0xE0u | (cp >> 12));
        tmp[1] = (char)(0x80u | ((cp >> 6) & 0x3Fu));
        tmp[2] = (char)(0x80u | (cp & 0x3Fu));
        n = 3;
    } else if (cp <= 0x10FFFFu) {
        tmp[0] = (char)(0xF0u | (cp >> 18));
        tmp[1] = (char)(0x80u | ((cp >> 12) & 0x3Fu));
        tmp[2] = (char)(0x80u | ((cp >> 6) & 0x3Fu));
        tmp[3] = (char)(0x80u | (cp & 0x3Fu));
        n = 4;
    }
    out_bytes(o, tmp, n);
}

static bool parse_json_string(const char **pp, char *out, size_t cap) {
    const char *p = skip_ws(*pp);
    if (p == NULL || *p != '"')
        return false;
    p++;
    StrOut o = {out, cap, 0, false};
    if (out != NULL && cap > 0)
        out[0] = '\0';
    while (*p != '\0') {
        unsigned char c = (unsigned char)*p;
        if (c == '"') {
            if (out != NULL && cap > 0)
                out[o.pos] = '\0';
            *pp = p + 1;
            return true;
        }
        if (c < 0x20u)
            return false;
        if (c != '\\') {
            size_t n = utf8_len(c);
            if (n == 0)
                return false;
            for (size_t i = 1; i < n; i++) {
                if (((unsigned char)p[i] & 0xC0u) != 0x80u)
                    return false;
            }
            out_bytes(&o, p, n);
            p += n;
            continue;
        }
        p++;
        switch (*p) {
        case '"':
        case '\\':
        case '/':
            push_utf8(&o, (unsigned char)*p);
            p++;
            break;
        case 'b':
            push_utf8(&o, '\b');
            p++;
            break;
        case 'f':
            push_utf8(&o, '\f');
            p++;
            break;
        case 'n':
            push_utf8(&o, '\n');
            p++;
            break;
        case 'r':
            push_utf8(&o, '\r');
            p++;
            break;
        case 't':
            push_utf8(&o, '\t');
            p++;
            break;
        case 'u': {
            uint32_t hi = 0;
            if (!parse_u16_hex(p + 1, &hi))
                return false;
            p += 5;
            if (hi >= 0xD800u && hi <= 0xDBFFu && p[0] == '\\' && p[1] == 'u') {
                uint32_t lo = 0;
                if (parse_u16_hex(p + 2, &lo) && lo >= 0xDC00u && lo <= 0xDFFFu) {
                    p += 6;
                    uint32_t cp = 0x10000u + (((hi - 0xD800u) << 10) | (lo - 0xDC00u));
                    push_utf8(&o, cp);
                    break;
                }
            }
            push_utf8(&o, hi);
            break;
        }
        default:
            return false;
        }
    }
    return false;
}

static bool parse_json_opt_string(const char **pp, char *out, size_t cap) {
    const char *p = skip_ws(*pp);
    if (strncmp(p, "null", 4) == 0) {
        if (out != NULL && cap > 0)
            out[0] = '\0';
        *pp = p + 4;
        return true;
    }
    return parse_json_string(pp, out, cap);
}

static bool parse_json_bool(const char **pp, bool *out) {
    const char *p = skip_ws(*pp);
    if (strncmp(p, "true", 4) == 0) {
        *out = true;
        *pp = p + 4;
        return true;
    }
    if (strncmp(p, "false", 5) == 0) {
        *out = false;
        *pp = p + 5;
        return true;
    }
    return false;
}

static bool parse_json_u64(const char **pp, uint64_t *out) {
    const char *p = skip_ws(*pp);
    if (*p < '0' || *p > '9')
        return false;
    uint64_t val = 0;
    while (*p >= '0' && *p <= '9') {
        val = val * 10u + (uint64_t)(*p - '0');
        p++;
    }
    *out = val;
    *pp = p;
    return true;
}

/* Far deeper than any reply, and nowhere near the end of the stack. */
#define MAX_JSON_DEPTH 64

static bool skip_json_nested(const char **pp, int depth);

static bool skip_json_compound(const char **pp, char open, char close, int depth) {
    if (depth == MAX_JSON_DEPTH)
        return false;
    const char *p = skip_ws(*pp);
    if (*p != open)
        return false;
    p = skip_ws(p + 1);
    if (*p == close) {
        *pp = p + 1;
        return true;
    }
    for (;;) {
        if (open == '{') {
            if (!parse_json_string(&p, NULL, 0))
                return false;
            p = skip_ws(p);
            if (*p != ':')
                return false;
            p++;
        }
        if (!skip_json_nested(&p, depth + 1))
            return false;
        p = skip_ws(p);
        if (*p == ',') {
            p = skip_ws(p + 1);
            continue;
        }
        if (*p == close) {
            *pp = p + 1;
            return true;
        }
        return false;
    }
}

static bool skip_json_nested(const char **pp, int depth) {
    const char *p = skip_ws(*pp);
    if (*p == '"')
        return parse_json_string(&p, NULL, 0) ? (*pp = p, true) : false;
    if (*p == '{')
        return skip_json_compound(pp, '{', '}', depth);
    if (*p == '[')
        return skip_json_compound(pp, '[', ']', depth);
    if (strncmp(p, "true", 4) == 0) {
        *pp = p + 4;
        return true;
    }
    if (strncmp(p, "false", 5) == 0) {
        *pp = p + 5;
        return true;
    }
    if (strncmp(p, "null", 4) == 0) {
        *pp = p + 4;
        return true;
    }
    if (*p == '-' || (*p >= '0' && *p <= '9')) {
        if (*p == '-')
            p++;
        if (*p < '0' || *p > '9')
            return false;
        while (*p >= '0' && *p <= '9')
            p++;
        if (*p == '.') {
            p++;
            while (*p >= '0' && *p <= '9')
                p++;
        }
        if (*p == 'e' || *p == 'E') {
            p++;
            if (*p == '+' || *p == '-')
                p++;
            while (*p >= '0' && *p <= '9')
                p++;
        }
        *pp = p;
        return true;
    }
    return false;
}

static bool skip_json_value(const char **pp) {
    return skip_json_nested(pp, 0);
}

static bool extract_root_meta(const char *json, char *err, size_t err_cap) {
    const char *p = skip_ws(json);
    if (p == NULL || *p != '{')
        return false;
    p = skip_ws(p + 1);
    bool has_ok = false;
    bool ok_val = false;
    char root_err[512] = "";
    if (*p != '}') {
        char key[64];
        for (;;) {
            if (!parse_json_string(&p, key, sizeof(key)))
                return false;
            p = skip_ws(p);
            if (*p != ':')
                return false;
            p = skip_ws(p + 1);
            bool ok = true;
            if (strcmp(key, "ok") == 0) {
                ok = parse_json_bool(&p, &ok_val);
                has_ok = true;
            } else if (strcmp(key, "error") == 0) {
                ok = parse_json_opt_string(&p, root_err, sizeof(root_err));
            } else {
                ok = skip_json_value(&p);
            }
            if (!ok)
                return false;
            p = skip_ws(p);
            if (*p == ',') {
                p = skip_ws(p + 1);
                continue;
            }
            if (*p == '}') {
                p = skip_ws(p + 1);
                break;
            }
            return false;
        }
    }
    if (*p != '\0')
        return false;
    if (!has_ok || !ok_val) {
        copy_str(err, err_cap, root_err[0] != '\0' ? root_err : "te-plugin 執行失敗");
        return false;
    }
    return true;
}

static bool parse_catalog_plugin_obj(const char **pp, TeCatalogPlugin *out) {
    const char *p = skip_ws(*pp);
    if (*p != '{')
        return false;
    memset(out, 0, sizeof(*out));
    copy_str(out->kind, sizeof(out->kind), "data");
    copy_str(out->trust, sizeof(out->trust), "third-party");
    p = skip_ws(p + 1);
    if (*p == '}') {
        *pp = p + 1;
        return true;
    }
    char key[64];
    for (;;) {
        if (!parse_json_string(&p, key, sizeof(key)))
            return false;
        p = skip_ws(p);
        if (*p != ':')
            return false;
        p = skip_ws(p + 1);
        bool ok = true;
        if (strcmp(key, "id") == 0)
            ok = parse_json_string(&p, out->id, sizeof(out->id));
        else if (strcmp(key, "name") == 0)
            ok = parse_json_string(&p, out->name, sizeof(out->name));
        else if (strcmp(key, "version") == 0)
            ok = parse_json_string(&p, out->version, sizeof(out->version));
        else if (strcmp(key, "kind") == 0)
            ok = parse_json_string(&p, out->kind, sizeof(out->kind));
        else if (strcmp(key, "trust") == 0)
            ok = parse_json_string(&p, out->trust, sizeof(out->trust));
        else if (strcmp(key, "license") == 0)
            ok = parse_json_string(&p, out->license, sizeof(out->license));
        else if (strcmp(key, "author") == 0)
            ok = parse_json_opt_string(&p, out->author, sizeof(out->author));
        else if (strcmp(key, "homepage") == 0)
            ok = parse_json_opt_string(&p, out->homepage, sizeof(out->homepage));
        else if (strcmp(key, "description") == 0)
            ok = parse_json_opt_string(&p, out->description, sizeof(out->description));
        else if (strcmp(key, "installed_version") == 0)
            ok = parse_json_opt_string(&p, out->installed_version, sizeof(out->installed_version));
        else if (strcmp(key, "supported") == 0)
            ok = parse_json_bool(&p, &out->supported);
        else if (strcmp(key, "installed") == 0)
            ok = parse_json_bool(&p, &out->installed);
        else if (strcmp(key, "update_available") == 0)
            ok = parse_json_bool(&p, &out->update_available);
        else if (strcmp(key, "size") == 0) {
            const char *t = skip_ws(p);
            if (strncmp(t, "null", 4) == 0) {
                p = t + 4;
                out->has_size = false;
            } else {
                ok = parse_json_u64(&p, &out->size);
                out->has_size = ok;
            }
        } else {
            ok = skip_json_value(&p);
        }
        if (!ok)
            return false;
        p = skip_ws(p);
        if (*p == ',') {
            p = skip_ws(p + 1);
            continue;
        }
        if (*p == '}') {
            *pp = p + 1;
            return true;
        }
        return false;
    }
}

/* An array of plugins; those past TE_CATALOG_MAX_PLUGINS are dropped. */
static bool parse_plugin_list(const char **pp, TeCatalogPlugin *plugins, size_t *count) {
    const char *p = skip_ws(*pp);
    if (*p != '[')
        return false;
    p = skip_ws(p + 1);
    if (*p == ']') {
        *pp = p + 1;
        return true;
    }
    for (;;) {
        TeCatalogPlugin item;
        if (!parse_catalog_plugin_obj(&p, &item))
            return false;
        if (*count < TE_CATALOG_MAX_PLUGINS)
            plugins[(*count)++] = item;
        p = skip_ws(p);
        if (*p == ',') {
            p = skip_ws(p + 1);
            continue;
        }
        if (*p != ']')
            return false;
        *pp = p + 1;
        return true;
    }
}

static bool parse_response(const char *json, TeCatalogResponse *out, char *err, size_t err_cap) {
    memset(out, 0, sizeof(*out));
    if (!extract_root_meta(json, err, err_cap))
        return false;

    const char *p = skip_ws(json);
    p = skip_ws(p + 1);
    if (*p == '}')
        return true;
    char key[64];
    for (;;) {
        if (!parse_json_string(&p, key, sizeof(key)))
            return false;
        p = skip_ws(p);
        if (*p != ':')
            return false;
        p = skip_ws(p + 1);
        bool ok = true;
        if (strcmp(key, "official") == 0)
            ok = parse_json_bool(&p, &out->official);
        else if (strcmp(key, "catalog_url") == 0)
            ok = parse_json_string(&p, out->catalog_url, sizeof(out->catalog_url));
        else if (strcmp(key, "plugins") == 0)
            ok = parse_plugin_list(&p, out->plugins, &out->count);
        else
            ok = skip_json_value(&p);
        if (!ok)
            return false;
        p = skip_ws(p);
        if (*p == ',') {
            p = skip_ws(p + 1);
            continue;
        }
        if (*p == '}')
            break;
        return false;
    }
    return true;
}

static bool parse_install(const char *json, TePluginInstallResult *out, char *err, size_t err_cap) {
    memset(out, 0, sizeof(*out));
    if (!extract_root_meta(json, err, err_cap))
        return false;
    const char *p = skip_ws(json);
    p = skip_ws(p + 1);
    if (*p == '}')
        return true;
    char key[64];
    for (;;) {
        if (!parse_json_string(&p, key, sizeof(key)))
            return false;
        p = skip_ws(p);
        if (*p != ':')
            return false;
        p = skip_ws(p + 1);
        bool ok = true;
        if (strcmp(key, "name") == 0)
            ok = parse_json_string(&p, out->name, sizeof(out->name));
        else
            ok = skip_json_value(&p);
        if (!ok)
            return false;
        p = skip_ws(p);
        if (*p == ',') {
            p = skip_ws(p + 1);
            continue;
        }
        if (*p == '}')
            break;
        return false;
    }
    return true;
}

static bool parse_inspect(const char *json, TePluginInspectResult *out, char *err, size_t err_cap) {
    memset(out, 0, sizeof(*out));
    if (!extract_root_meta(json, err, err_cap))
        return false;
    const char *p = skip_ws(json);
    p = skip_ws(p + 1);
    if (*p == '}')
        return true;
    char key[64];
    for (;;) {
        if (!parse_json_string(&p, key, sizeof(key)))
            return false;
        p = skip_ws(p);
        if (*p != ':')
            return false;
        p = skip_ws(p + 1);
        bool ok = true;
        if (strcmp(key, "id") == 0)
            ok = parse_json_string(&p, out->id, sizeof(out->id));
        else if (strcmp(key, "name") == 0)
            ok = parse_json_string(&p, out->name, sizeof(out->name));
        else if (strcmp(key, "kind") == 0)
            ok = parse_json_string(&p, out->kind, sizeof(out->kind));
        else if (strcmp(key, "license") == 0)
            ok = parse_json_string(&p, out->license, sizeof(out->license));
        else if (strcmp(key, "author") == 0)
            ok = parse_json_opt_string(&p, out->author, sizeof(out->author));
        else if (strcmp(key, "homepage") == 0)
            ok = parse_json_opt_string(&p, out->homepage, sizeof(out->homepage));
        else if (strcmp(key, "description") == 0)
            ok = parse_json_opt_string(&p, out->description, sizeof(out->description));
        else if (strcmp(key, "archive_url") == 0)
            ok = parse_json_string(&p, out->archive_url, sizeof(out->archive_url));
        else if (strcmp(key, "sha256") == 0)
            ok = parse_json_string(&p, out->sha256, sizeof(out->sha256));
        else if (strcmp(key, "installed") == 0)
            ok = parse_json_bool(&p, &out->installed);
        else if (strcmp(key, "installed_version") == 0)
            ok = parse_json_opt_string(&p, out->installed_version, sizeof(out->installed_version));
        else
            ok = skip_json_value(&p);
        if (!ok)
            return false;
        p = skip_ws(p);
        if (*p == ',') {
            p = skip_ws(p + 1);
            continue;
        }
        if (*p == '}')
            break;
        return false;
    }
    return true;
}

/* `json` starts with the object, whose whole text was read once already. */
static bool parse_update_obj(const char *json, TeUpdateCheck *out) {
    bool available = false;
    const char *p = skip_ws(json);
    if (*p != '{')
        return false;
    p = skip_ws(p + 1);
    char key[64];
    for (;;) {
        if (!parse_json_string(&p, key, sizeof(key)))
            return false;
        p = skip_ws(p);
        if (*p != ':')
            return false;
        p = skip_ws(p + 1);
        bool ok = true;
        if (strcmp(key, "update_available") == 0)
            ok = parse_json_bool(&p, &available);
        else if (strcmp(key, "version") == 0)
            ok = parse_json_opt_string(&p, out->version, sizeof(out->version));
        else if (strcmp(key, "page_url") == 0)
            ok = parse_json_opt_string(&p, out->page_url, sizeof(out->page_url));
        else if (strcmp(key, "update_error") == 0)
            ok = parse_json_opt_string(&p, out->error, sizeof(out->error));
        else if (strcmp(key, "plugins") == 0)
            ok = parse_plugin_list(&p, out->plugins, &out->plugin_count);
        else if (strcmp(key, "plugins_error") == 0)
            ok = parse_json_opt_string(&p, out->plugins_error, sizeof(out->plugins_error));
        else
            ok = skip_json_value(&p);
        if (!ok)
            return false;
        p = skip_ws(p);
        if (*p == ',') {
            p = skip_ws(p + 1);
            continue;
        }
        if (*p == '}')
            break;
        return false;
    }
    if (!available)
        out->version[0] = '\0';
    if (!available || strncmp(out->page_url, RELEASE_PAGES, strlen(RELEASE_PAGES)) != 0)
        out->page_url[0] = '\0';
    return !available || out->version[0] != '\0';
}

static bool parse_update(const char *json, TeUpdateCheck *out, char *err, size_t err_cap) {
    memset(out, 0, sizeof(*out));
    return extract_root_meta(json, err, err_cap) && parse_update_obj(json, out);
}

/* The value of `name` in the root object, which was read once already; NULL without one. */
static const char *root_value(const char *json, const char *name) {
    const char *p = skip_ws(skip_ws(json) + 1);
    char key[64];
    while (parse_json_string(&p, key, sizeof(key))) {
        p = skip_ws(skip_ws(p) + 1);
        if (strcmp(key, name) == 0)
            return p;
        if (!skip_json_value(&p))
            return NULL;
        p = skip_ws(p);
        if (*p != ',')
            return NULL;
        p = skip_ws(p + 1);
    }
    return NULL;
}

static const char *const AUTO_NAMES[] = {"off", "notify", "download"};

static bool parse_auto(const char *json, TeAutoUpdate *out, char *err, size_t err_cap) {
    *out = TE_AUTO_UNSET;
    if (!extract_root_meta(json, err, err_cap))
        return false;
    const char *value = root_value(json, "auto");
    char name[16];
    if (value == NULL || !parse_json_opt_string(&value, name, sizeof(name)))
        return false;
    for (size_t i = 0; i < sizeof(AUTO_NAMES) / sizeof(AUTO_NAMES[0]); i++) {
        if (strcmp(name, AUTO_NAMES[i]) == 0)
            *out = (TeAutoUpdate)i;
    }
    return *out != TE_AUTO_UNSET || name[0] == '\0';
}

static bool parse_background(const char *json, bool *announce, TeUpdateCheck *out, char *err,
                             size_t err_cap) {
    *announce = false;
    memset(out, 0, sizeof(*out));
    if (!extract_root_meta(json, err, err_cap))
        return false;
    bool found = false;
    const char *value = root_value(json, "announce");
    if (value != NULL && !parse_json_bool(&value, &found))
        return false;
    if (!found)
        return true;
    value = root_value(json, "updates");
    *announce = value != NULL && parse_update_obj(value, out);
    return *announce;
}

/* Every reply that cannot be read gets one message; only an `error` text that te-plugin itself
 * sent is shown as it is. */
static bool parsed(bool ok, char *err, size_t err_cap) {
    if (!ok && err != NULL && err_cap > 0 && err[0] == '\0')
        copy_str(err, err_cap, "te-plugin 的回應無法解析");
    return ok;
}

static void clear_text(char *err, size_t err_cap) {
    if (err != NULL && err_cap > 0)
        err[0] = '\0';
}

bool te_catalog_parse_response_json(const char *json, TeCatalogResponse *out, char *err,
                                    size_t err_cap) {
    clear_text(err, err_cap);
    return parsed(parse_response(json, out, err, err_cap), err, err_cap);
}

bool te_catalog_parse_install_json(const char *json, TePluginInstallResult *out, char *err,
                                   size_t err_cap) {
    clear_text(err, err_cap);
    return parsed(parse_install(json, out, err, err_cap), err, err_cap);
}

bool te_catalog_parse_inspect_json(const char *json, TePluginInspectResult *out, char *err,
                                   size_t err_cap) {
    clear_text(err, err_cap);
    return parsed(parse_inspect(json, out, err, err_cap), err, err_cap);
}

bool te_update_parse_json(const char *json, TeUpdateCheck *out, char *err, size_t err_cap) {
    clear_text(err, err_cap);
    return parsed(parse_update(json, out, err, err_cap), err, err_cap);
}

const char *te_auto_update_name(TeAutoUpdate choice) {
    return choice < TE_AUTO_UNSET ? AUTO_NAMES[choice] : AUTO_NAMES[TE_AUTO_OFF];
}

bool te_auto_update_parse_json(const char *json, TeAutoUpdate *out, char *err, size_t err_cap) {
    clear_text(err, err_cap);
    return parsed(parse_auto(json, out, err, err_cap), err, err_cap);
}

bool te_background_parse_json(const char *json, bool *announce, TeUpdateCheck *out, char *err,
                              size_t err_cap) {
    clear_text(err, err_cap);
    return parsed(parse_background(json, announce, out, err, err_cap), err, err_cap);
}

bool te_update_notice(const TeUpdateCheck *check, char *title, char *text, size_t cap) {
    bool release = check->error[0] == '\0' && check->version[0] != '\0';
    bool plugins = check->plugins_error[0] == '\0' && check->plugin_count > 0;
    title[0] = text[0] = '\0';
    if (release)
        te_update_release_text(check, title, cap);
    if (plugins)
        te_update_plugins_text(check, release ? text : title, cap);
    return release || plugins;
}

void te_update_release_text(const TeUpdateCheck *check, char *out, size_t out_cap) {
    if (check->error[0] != '\0')
        snprintf(out, out_cap, "無法檢查更新：%s", check->error);
    else if (check->version[0] != '\0')
        snprintf(out, out_cap, "有新版 %s", check->version);
    else
        snprintf(out, out_cap, "已是最新版本");
}

void te_update_plugins_text(const TeUpdateCheck *check, char *out, size_t out_cap) {
    if (check->plugins_error[0] != '\0') {
        snprintf(out, out_cap, "無法檢查外掛：%s", check->plugins_error);
        return;
    }
    out[0] = '\0';
    for (size_t i = 0; i < check->plugin_count; i++) {
        const char *before = i == 0 ? "外掛有新版：" : "、";
        const char *name = check->plugins[i].name;
        if (strlen(out) + strlen(before) + strlen(name) + sizeof("…") > out_cap) {
            append_str(out, out_cap, "…");
            return;
        }
        append_str(out, out_cap, before);
        append_str(out, out_cap, name);
    }
}

void te_update_forget_plugin(TeUpdateCheck *check, const char *id, const char *version) {
    for (size_t i = 0; i < check->plugin_count; i++) {
        TeCatalogPlugin *plugin = &check->plugins[i];
        if (strcmp(plugin->id, id) != 0 || strcmp(plugin->version, version) != 0)
            continue;
        check->plugin_count--;
        memmove(plugin, plugin + 1, (check->plugin_count - i) * sizeof(*plugin));
        return;
    }
}

const char *te_catalog_trust_label(const char *trust) {
    if (trust != NULL && strcmp(trust, "official") == 0)
        return "官方";
    if (trust != NULL && strcmp(trust, "verified") == 0)
        return "已驗證";
    return "第三方";
}

const char *te_catalog_kind_label(const char *kind) {
    if (kind != NULL && strcmp(kind, "program") == 0)
        return "程式";
    return "資料包";
}

const char *te_catalog_status_label(const TeCatalogPlugin *plugin) {
    if (!plugin->supported)
        return "不支援";
    if (plugin->update_available)
        return "可更新";
    if (plugin->installed)
        return "已安裝";
    return NULL;
}

void te_catalog_format_row(const TeCatalogPlugin *plugin, char *out, size_t out_cap) {
    snprintf(out, out_cap, "%s　%s　[%s] [%s]", plugin->name, plugin->version,
             te_catalog_trust_label(plugin->trust), te_catalog_kind_label(plugin->kind));
    const char *status = te_catalog_status_label(plugin);
    if (status != NULL) {
        append_str(out, out_cap, "　");
        append_str(out, out_cap, status);
    }
}

/* One line each, only what the entry has: description, "license・author", homepage and the
 * installed version. */
void te_catalog_format_detail(const TeCatalogPlugin *plugin, char *out, size_t out_cap) {
    out[0] = '\0';
    if (plugin->description[0] != '\0')
        append_str(out, out_cap, plugin->description);
    if (plugin->license[0] != '\0' || plugin->author[0] != '\0') {
        if (out[0] != '\0')
            append_str(out, out_cap, "\n");
        append_str(out, out_cap, plugin->license);
        if (plugin->license[0] != '\0' && plugin->author[0] != '\0')
            append_str(out, out_cap, "・");
        append_str(out, out_cap, plugin->author);
    }
    if (plugin->homepage[0] != '\0') {
        if (out[0] != '\0')
            append_str(out, out_cap, "\n");
        append_str(out, out_cap, plugin->homepage);
    }
    if (plugin->installed_version[0] != '\0') {
        if (out[0] != '\0')
            append_str(out, out_cap, "\n");
        append_str(out, out_cap, "已安裝 ");
        append_str(out, out_cap, plugin->installed_version);
    }
}
