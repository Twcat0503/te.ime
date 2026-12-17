#ifndef TEIME_SETTINGS_SYNC_MODEL_H
#define TEIME_SETTINGS_SYNC_MODEL_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#define TE_SYNC_QUICK_LOCAL_COUNT 6
#define TE_SYNC_INTERVAL_COUNT 5

extern const char *const te_sync_quick_local_keys[TE_SYNC_QUICK_LOCAL_COUNT];
extern const char *const te_sync_quick_local_labels[TE_SYNC_QUICK_LOCAL_COUNT];
extern const uint64_t te_sync_intervals[TE_SYNC_INTERVAL_COUNT];
extern const char *const te_sync_interval_labels[TE_SYNC_INTERVAL_COUNT];

typedef struct {
    bool settings;
    bool keymaps;
    bool custom_words;
    bool learned;
    char local_settings[1024];
} TeSyncOptions;

typedef struct {
    bool enabled;
    bool has_every;
    uint64_t every;
    char mechanism[64];
    char detail[512];
} TeSyncAutostart;

typedef struct {
    bool configured;
    bool disabled;
    char device[64];
    char backend[32];
    char target[1024];
    char ime_dir[1024];
    uint64_t last_sync;
    char secret_storage[64];
    TeSyncOptions options;
    TeSyncAutostart autostart;
} TeSyncStatus;

typedef struct {
    uint64_t devices;
    uint64_t skipped;
    uint64_t words;
    char files[1024];
    size_t file_count;
    bool forgot;
    bool uploaded;
} TeSyncReport;

typedef struct {
    bool made;
    char secret_storage[64];
    TeSyncReport report;
} TeSyncSetupResult;

typedef struct {
    char message[512];
    bool has_autostart;
    TeSyncAutostart autostart;
} TeSyncMessageResult;

bool te_sync_parse_status_json(const char *json, TeSyncStatus *out, char *err, size_t err_cap);
bool te_sync_parse_report_json(const char *json, TeSyncReport *out, char *err, size_t err_cap);
bool te_sync_parse_setup_json(const char *json, TeSyncSetupResult *out, char *err, size_t err_cap);
bool te_sync_parse_group_exists_json(const char *json, bool *out_exists, char *err, size_t err_cap);
bool te_sync_parse_options_json(const char *json, TeSyncOptions *out, char *err, size_t err_cap);
bool te_sync_parse_message_json(const char *json, TeSyncMessageResult *out, char *err,
                                size_t err_cap);

void te_sync_split_local_settings(const char *local_csv, bool quick[TE_SYNC_QUICK_LOCAL_COUNT],
                                  char *extra_out, size_t extra_cap);
bool te_sync_merge_local_settings(const bool quick[TE_SYNC_QUICK_LOCAL_COUNT],
                                  const char *extra_csv, char *spec_out, size_t spec_cap,
                                  char *err, size_t err_cap);

void te_sync_describe_report(const TeSyncReport *report, char *out, size_t out_cap);
const char *te_sync_secret_storage_label(const char *id);

#endif
