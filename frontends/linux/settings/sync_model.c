#include "sync_model.h"

#include <ctype.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

const char *const te_sync_quick_local_keys[TE_SYNC_QUICK_LOCAL_COUNT] = {
    "font_scale", "preset", "punctuation_preset", "caps_lock", "mode_scope", "code_mode_apps",
};

const char *const te_sync_quick_local_labels[TE_SYNC_QUICK_LOCAL_COUNT] = {
    "字級", "按鍵風格", "標點風格", "Caps Lock", "模式範圍", "Code 模式應用程式",
};

const uint64_t te_sync_intervals[TE_SYNC_INTERVAL_COUNT] = {60, 300, 900, 1800, 3600};

const char *const te_sync_interval_labels[TE_SYNC_INTERVAL_COUNT] = {
    "每 1 分鐘", "每 5 分鐘（預設）", "每 15 分鐘", "每 30 分鐘", "每 60 分鐘",
};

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

static void options_init_default(TeSyncOptions *opt) {
    memset(opt, 0, sizeof(*opt));
    opt->settings = true;
    opt->keymaps = true;
    opt->custom_words = true;
    opt->learned = true;
    copy_str(opt->local_settings, sizeof(opt->local_settings),
             "font_scale,preset,punctuation_preset");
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

static void push_utf8(char *buf, size_t cap, size_t *pos, uint32_t cp) {
    char tmp[4];
    size_t n = 0;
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
    if (cap > 0 && *pos + n < cap) {
        memcpy(buf + *pos, tmp, n);
        *pos += n;
    }
}

static bool parse_json_string(const char **pp, char *out, size_t cap) {
    const char *p = skip_ws(*pp);
    if (p == NULL || *p != '"')
        return false;
    p++;
    size_t pos = 0;
    if (out != NULL && cap > 0)
        out[0] = '\0';
    while (*p != '\0') {
        unsigned char c = (unsigned char)*p;
        if (c == '"') {
            if (out != NULL && cap > 0)
                out[pos] = '\0';
            *pp = p + 1;
            return true;
        }
        if (c < 0x20u)
            return false;
        if (c != '\\') {
            if (out != NULL && cap > 0 && pos + 1 < cap)
                out[pos++] = (char)c;
            p++;
            continue;
        }
        p++;
        switch (*p) {
        case '"':
        case '\\':
        case '/':
            push_utf8(out, cap, &pos, (unsigned char)*p);
            p++;
            break;
        case 'b':
            push_utf8(out, cap, &pos, '\b');
            p++;
            break;
        case 'f':
            push_utf8(out, cap, &pos, '\f');
            p++;
            break;
        case 'n':
            push_utf8(out, cap, &pos, '\n');
            p++;
            break;
        case 'r':
            push_utf8(out, cap, &pos, '\r');
            p++;
            break;
        case 't':
            push_utf8(out, cap, &pos, '\t');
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
                    push_utf8(out, cap, &pos, cp);
                    break;
                }
            }
            push_utf8(out, cap, &pos, hi);
            break;
        }
        default:
            return false;
        }
    }
    return false;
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

static bool parse_json_null(const char **pp) {
    const char *p = skip_ws(*pp);
    if (strncmp(p, "null", 4) == 0) {
        *pp = p + 4;
        return true;
    }
    return false;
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

static bool parse_string_list(const char **pp, char *out, size_t cap, size_t *out_count,
                              const char *sep) {
    const char *p = skip_ws(*pp);
    if (*p != '[')
        return false;
    if (out != NULL && cap > 0)
        out[0] = '\0';
    if (out_count != NULL)
        *out_count = 0;
    p = skip_ws(p + 1);
    if (*p == ']') {
        *pp = p + 1;
        return true;
    }
    char item[256];
    for (;;) {
        if (!parse_json_string(&p, item, sizeof(item)))
            return false;
        if (out != NULL && cap > 0) {
            if (out[0] != '\0')
                append_str(out, cap, sep);
            append_str(out, cap, item);
        }
        if (out_count != NULL)
            (*out_count)++;
        p = skip_ws(p);
        if (*p == ',') {
            p = skip_ws(p + 1);
            continue;
        }
        if (*p == ']') {
            *pp = p + 1;
            return true;
        }
        return false;
    }
}

static bool parse_options_obj(const char **pp, TeSyncOptions *out) {
    const char *p = skip_ws(*pp);
    if (*p != '{')
        return false;
    options_init_default(out);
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
        if (strcmp(key, "settings") == 0)
            ok = parse_json_bool(&p, &out->settings);
        else if (strcmp(key, "keymaps") == 0)
            ok = parse_json_bool(&p, &out->keymaps);
        else if (strcmp(key, "custom_words") == 0)
            ok = parse_json_bool(&p, &out->custom_words);
        else if (strcmp(key, "learned") == 0)
            ok = parse_json_bool(&p, &out->learned);
        else if (strcmp(key, "local_settings") == 0)
            ok = parse_string_list(&p, out->local_settings, sizeof(out->local_settings), NULL, ",");
        else
            ok = skip_json_value(&p);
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

static bool parse_autostart_obj(const char **pp, TeSyncAutostart *out) {
    const char *p = skip_ws(*pp);
    if (*p != '{')
        return false;
    memset(out, 0, sizeof(*out));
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
        if (strcmp(key, "enabled") == 0)
            ok = parse_json_bool(&p, &out->enabled);
        else if (strcmp(key, "every") == 0) {
            if (parse_json_null(&p)) {
                out->has_every = false;
                out->every = 0;
            } else {
                ok = parse_json_u64(&p, &out->every);
                out->has_every = ok;
            }
        } else
            ok = skip_json_value(&p);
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

static bool parse_report_obj(const char **pp, TeSyncReport *out) {
    const char *p = skip_ws(*pp);
    if (*p != '{')
        return false;
    memset(out, 0, sizeof(*out));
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
        if (strcmp(key, "devices") == 0)
            ok = parse_json_u64(&p, &out->devices);
        else if (strcmp(key, "skipped") == 0)
            ok = parse_json_u64(&p, &out->skipped);
        else if (strcmp(key, "words") == 0)
            ok = parse_json_u64(&p, &out->words);
        else if (strcmp(key, "files") == 0)
            ok = parse_string_list(&p, out->files, sizeof(out->files), &out->file_count, "、");
        else if (strcmp(key, "forgot") == 0)
            ok = parse_json_bool(&p, &out->forgot);
        else if (strcmp(key, "uploaded") == 0)
            ok = parse_json_bool(&p, &out->uploaded);
        else
            ok = skip_json_value(&p);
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

static bool extract_root_meta(const char *json, bool *ok_out, char *err, size_t err_cap) {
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
                ok = parse_json_string(&p, root_err, sizeof(root_err));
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
        copy_str(err, err_cap, root_err[0] != '\0' ? root_err : "te-sync 執行失敗");
        return false;
    }
    *ok_out = true;
    return true;
}

static bool parse_status(const char *json, TeSyncStatus *out, char *err, size_t err_cap) {
    memset(out, 0, sizeof(*out));
    options_init_default(&out->options);
    bool root_ok = false;
    if (!extract_root_meta(json, &root_ok, err, err_cap))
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
        if (strcmp(key, "configured") == 0)
            ok = parse_json_bool(&p, &out->configured);
        else if (strcmp(key, "disabled") == 0)
            ok = parse_json_bool(&p, &out->disabled);
        else if (strcmp(key, "backend") == 0)
            ok = parse_json_string(&p, out->backend, sizeof(out->backend));
        else if (strcmp(key, "target") == 0)
            ok = parse_json_string(&p, out->target, sizeof(out->target));
        else if (strcmp(key, "last_sync") == 0)
            ok = parse_json_u64(&p, &out->last_sync);
        else if (strcmp(key, "options") == 0)
            ok = parse_options_obj(&p, &out->options);
        else if (strcmp(key, "autostart") == 0)
            ok = parse_autostart_obj(&p, &out->autostart);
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
    if (!out->configured) {
        out->backend[0] = '\0';
        out->target[0] = '\0';
        out->last_sync = 0;
        options_init_default(&out->options);
    }
    return true;
}

static bool parse_report(const char *json, TeSyncReport *out, char *err, size_t err_cap) {
    bool root_ok = false;
    if (!extract_root_meta(json, &root_ok, err, err_cap))
        return false;
    const char *p = skip_ws(json);
    return parse_report_obj(&p, out);
}

static bool parse_setup(const char *json, TeSyncSetupResult *out, char *err, size_t err_cap) {
    memset(out, 0, sizeof(*out));
    bool root_ok = false;
    if (!extract_root_meta(json, &root_ok, err, err_cap))
        return false;

    bool has_report = false;
    const char *p = skip_ws(json);
    p = skip_ws(p + 1);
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
            if (strcmp(key, "made") == 0)
                ok = parse_json_bool(&p, &out->made);
            else if (strcmp(key, "report") == 0) {
                ok = parse_report_obj(&p, &out->report);
                has_report = ok;
            } else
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
    }
    return has_report;
}

static bool parse_group_exists(const char *json, bool *out_exists, char *err, size_t err_cap) {
    *out_exists = false;
    bool root_ok = false;
    if (!extract_root_meta(json, &root_ok, err, err_cap))
        return false;
    bool found = false;
    const char *p = skip_ws(json);
    p = skip_ws(p + 1);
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
            if (strcmp(key, "exists") == 0) {
                ok = parse_json_bool(&p, out_exists);
                found = ok;
            } else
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
    }
    return found;
}

static bool parse_options(const char *json, TeSyncOptions *out, char *err, size_t err_cap) {
    options_init_default(out);
    bool root_ok = false;
    if (!extract_root_meta(json, &root_ok, err, err_cap))
        return false;
    bool found = false;
    const char *p = skip_ws(json);
    p = skip_ws(p + 1);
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
            if (strcmp(key, "options") == 0) {
                ok = parse_options_obj(&p, out);
                found = ok;
            } else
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
    }
    return found;
}

static bool parse_message(const char *json, TeSyncMessageResult *out, char *err, size_t err_cap) {
    memset(out, 0, sizeof(*out));
    bool root_ok = false;
    if (!extract_root_meta(json, &root_ok, err, err_cap))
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
        if (strcmp(key, "message") == 0)
            ok = parse_json_string(&p, out->message, sizeof(out->message));
        else if (strcmp(key, "autostart") == 0) {
            ok = parse_autostart_obj(&p, &out->autostart);
            out->has_autostart = ok;
        } else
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

/* Every reply that cannot be read gets one message; only an `error` text that te-sync itself
 * sent is shown as it is. */
static bool parsed(bool ok, char *err, size_t err_cap) {
    if (!ok && err != NULL && err_cap > 0 && err[0] == '\0')
        copy_str(err, err_cap, "te-sync 的回應無法解析");
    return ok;
}

static void clear_text(char *err, size_t err_cap) {
    if (err != NULL && err_cap > 0)
        err[0] = '\0';
}

bool te_sync_parse_status_json(const char *json, TeSyncStatus *out, char *err, size_t err_cap) {
    clear_text(err, err_cap);
    return parsed(parse_status(json, out, err, err_cap), err, err_cap);
}

bool te_sync_parse_report_json(const char *json, TeSyncReport *out, char *err, size_t err_cap) {
    clear_text(err, err_cap);
    return parsed(parse_report(json, out, err, err_cap), err, err_cap);
}

bool te_sync_parse_setup_json(const char *json, TeSyncSetupResult *out, char *err, size_t err_cap) {
    clear_text(err, err_cap);
    return parsed(parse_setup(json, out, err, err_cap), err, err_cap);
}

bool te_sync_parse_group_exists_json(const char *json, bool *out_exists, char *err,
                                     size_t err_cap) {
    clear_text(err, err_cap);
    return parsed(parse_group_exists(json, out_exists, err, err_cap), err, err_cap);
}

bool te_sync_parse_options_json(const char *json, TeSyncOptions *out, char *err, size_t err_cap) {
    clear_text(err, err_cap);
    return parsed(parse_options(json, out, err, err_cap), err, err_cap);
}

bool te_sync_parse_message_json(const char *json, TeSyncMessageResult *out, char *err,
                                size_t err_cap) {
    clear_text(err, err_cap);
    return parsed(parse_message(json, out, err, err_cap), err, err_cap);
}

static void trim_lower_token(const char *start, size_t len, char *out, size_t cap) {
    while (len > 0 && isspace((unsigned char)*start)) {
        start++;
        len--;
    }
    while (len > 0 && isspace((unsigned char)start[len - 1]))
        len--;
    size_t pos = 0;
    for (size_t i = 0; i < len && pos + 1 < cap; i++)
        out[pos++] = (char)tolower((unsigned char)start[i]);
    out[pos] = '\0';
}

static bool csv_contains(const char *csv, const char *needle) {
    const char *p = csv;
    while (*p != '\0') {
        const char *comma = strchr(p, ',');
        size_t len = comma != NULL ? (size_t)(comma - p) : strlen(p);
        while (len > 0 && isspace((unsigned char)*p)) {
            p++;
            len--;
        }
        while (len > 0 && isspace((unsigned char)p[len - 1]))
            len--;
        if (strlen(needle) == len && strncmp(p, needle, len) == 0)
            return true;
        if (comma == NULL)
            break;
        p = comma + 1;
    }
    return false;
}

static bool is_valid_setting_key(const char *key) {
    if (key == NULL || *key == '\0')
        return false;
    for (const char *p = key; *p != '\0'; p++) {
        unsigned char c = (unsigned char)*p;
        if (!((c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') || c == '_' || c == '.' ||
              c == '-'))
            return false;
    }
    return true;
}

void te_sync_split_local_settings(const char *local_csv, bool quick[TE_SYNC_QUICK_LOCAL_COUNT],
                                  char *extra_out, size_t extra_cap) {
    for (size_t i = 0; i < TE_SYNC_QUICK_LOCAL_COUNT; i++)
        quick[i] = false;
    if (extra_out != NULL && extra_cap > 0)
        extra_out[0] = '\0';
    if (local_csv == NULL)
        return;

    char token[128];
    const char *p = local_csv;
    while (*p != '\0') {
        const char *comma = strchr(p, ',');
        size_t len = comma != NULL ? (size_t)(comma - p) : strlen(p);
        trim_lower_token(p, len, token, sizeof(token));
        if (token[0] != '\0' && strcmp(token, "disabled_plugins") != 0) {
            if (strcmp(token, "font_scale") == 0)
                quick[0] = true;
            else if (strcmp(token, "preset") == 0)
                quick[1] = true;
            else if (strcmp(token, "punctuation_preset") == 0)
                quick[2] = true;
            else if (strcmp(token, "caps_lock") == 0)
                quick[3] = true;
            else if (strcmp(token, "mode_scope") == 0)
                quick[4] = true;
            else if (strcmp(token, "code_mode_apps") == 0 ||
                     strcmp(token, "code_mode_exclude_apps") == 0)
                quick[5] = true;
            else if (extra_out != NULL && extra_cap > 0 && !csv_contains(extra_out, token)) {
                if (extra_out[0] != '\0')
                    append_str(extra_out, extra_cap, ", ");
                append_str(extra_out, extra_cap, token);
            }
        }
        if (comma == NULL)
            break;
        p = comma + 1;
    }
}

bool te_sync_merge_local_settings(const bool quick[TE_SYNC_QUICK_LOCAL_COUNT],
                                  const char *extra_csv, char *spec_out, size_t spec_cap,
                                  char *err, size_t err_cap) {
    if (spec_out == NULL || spec_cap == 0)
        return false;
    spec_out[0] = '\0';

    const char *fixed[7] = {
        quick[0] ? "font_scale" : NULL,
        quick[1] ? "preset" : NULL,
        quick[2] ? "punctuation_preset" : NULL,
        quick[3] ? "caps_lock" : NULL,
        quick[4] ? "mode_scope" : NULL,
        quick[5] ? "code_mode_apps" : NULL,
        quick[5] ? "code_mode_exclude_apps" : NULL,
    };
    for (size_t i = 0; i < 7; i++) {
        if (fixed[i] != NULL && !csv_contains(spec_out, fixed[i])) {
            if (spec_out[0] != '\0')
                append_str(spec_out, spec_cap, ",");
            append_str(spec_out, spec_cap, fixed[i]);
        }
    }

    if (extra_csv != NULL) {
        char token[128];
        const char *p = extra_csv;
        while (*p != '\0') {
            const char *comma = strchr(p, ',');
            size_t len = comma != NULL ? (size_t)(comma - p) : strlen(p);
            trim_lower_token(p, len, token, sizeof(token));
            if (token[0] != '\0' && strcmp(token, "disabled_plugins") != 0) {
                if (!is_valid_setting_key(token)) {
                    snprintf(err, err_cap, "不認得的設定：%s", token);
                    return false;
                }
                if (!csv_contains(spec_out, token)) {
                    if (spec_out[0] != '\0')
                        append_str(spec_out, spec_cap, ",");
                    append_str(spec_out, spec_cap, token);
                }
            }
            if (comma == NULL)
                break;
            p = comma + 1;
        }
    }
    if (spec_out[0] == '\0')
        copy_str(spec_out, spec_cap, "none");
    return true;
}

void te_sync_describe_report(const TeSyncReport *report, char *out, size_t out_cap) {
    if (out == NULL || out_cap == 0)
        return;
    out[0] = '\0';
    if (report->devices == 0)
        snprintf(out, out_cap, "已同步");
    else
        snprintf(out, out_cap, "已同步（其他 %llu 台裝置）", (unsigned long long)report->devices);
    if (report->words > 0) {
        char seg[64];
        snprintf(seg, sizeof(seg), "・新增 %llu 個詞", (unsigned long long)report->words);
        append_str(out, out_cap, seg);
    }
    if (report->file_count > 0) {
        append_str(out, out_cap, "・更新 ");
        append_str(out, out_cap, report->files);
    }
    if (report->forgot)
        append_str(out, out_cap, "・已清除記住的詞");
    if (report->uploaded)
        append_str(out, out_cap, "・已上傳");
    if (report->skipped > 0) {
        char seg[64];
        snprintf(seg, sizeof(seg), "・%llu 份無法讀取", (unsigned long long)report->skipped);
        append_str(out, out_cap, seg);
    }
}

void te_sync_last_sync_text(uint64_t last_sync, uint64_t now, char *out, size_t out_cap) {
    if (last_sync == 0) {
        copy_str(out, out_cap, "尚未同步");
        return;
    }
    /* A time ahead of this clock (the clocks of two devices differ) also reads as just now. */
    unsigned long long secs = now > last_sync ? now - last_sync : 0;
    if (secs < 60)
        copy_str(out, out_cap, "剛剛");
    else if (secs < 3600)
        snprintf(out, out_cap, "%llu 分鐘前", secs / 60);
    else if (secs < 86400)
        snprintf(out, out_cap, "%llu 小時前", secs / 3600);
    else
        snprintf(out, out_cap, "%llu 天前", secs / 86400);
}

void te_sync_status_line(const TeSyncStatus *status, uint64_t now, char *out, size_t out_cap) {
    if (status == NULL) {
        copy_str(out, out_cap, "無法讀取同步狀態");
    } else if (status->disabled) {
        copy_str(out, out_cap, "");
    } else if (!status->configured) {
        copy_str(out, out_cap, "尚未設定");
    } else {
        char when[64];
        te_sync_last_sync_text(status->last_sync, now, when, sizeof(when));
        snprintf(out, out_cap, "上次同步：%s", when);
    }
}
