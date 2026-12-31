#pragma once
#include <stdint.h>
// Numeric values are also read by build.rs for the Rust side of the ABI.
#define GCD_PASSWORD_MAX 1024
#define GCD_INTENT_MAX 32768
#define GCD_CONTROL_BYTES 12
#define GCD_VIEWER_INPUT 0
#define GCD_VIEWER_LOCK 1
#define GCD_VIEWER_ALIVE 2
#define GCD_MEDIA_REVEAL 3
#define GCD_MEDIA_HIDE 4
#define GCD_COPY_TEXT 4
#define GCD_COPY_PDF 5
#define GCD_COPY_LIMIT 8388608
#define GCD_COPY_LIFETIME_MS 30000
#define GCD_PROMPT_CONFIRM 0
#define GCD_PROMPT_UNLOCK 1
#define GCD_PROMPT_NEW 2
#define GCD_PROMPT_DELETE 3
#define GCD_PROMPT_REPLACE 4
#define GCD_PROMPT_REMOVE_PROFILES 5
#define GCD_PROMPT_UPDATE_BUNDLE 6
#define GCD_PROMPT_REMOVE_RING 7
#define GCD_PROMPT_DELETE_COVERED 8
#define GCD_PATTERN_OPEN 0
#define GCD_PATTERN_CREATE 1
#define GCD_PATTERN_EXPORT 2
#define GCD_PATTERN_IMPORT 3
#define GCD_PATTERN_RESTORE_LOCAL 4
#define GCD_PICK_ADD 0
#define GCD_PICK_IMPORT 1
#define GCD_PICK_COPY 2
#define GCD_PICK_EXPORT 3
#define GCD_PICK_LINK 4
#define GCD_PICK_SAVE_PROFILE 5
#define GCD_PICK_OPEN_PROFILE 6
#define GCD_PICK_TEST 7
#define GCD_PICK_RESTORE 8
#define GCD_LOCK_DESKTOP 1
#define GCD_LOCK_EXPIRED 2
#define GCD_LOCK_DIALOG 3
#define GCD_IDLE_SECONDS 300
#define GCD_FULL_IDLE_SECONDS 1800
#define GCD_RESUME_ATTEMPTS 3
#define GCD_SESSION_SECONDS 14400

void gcd_request(const char *, const char **);
void gcd_tick(void);
void gcd_idle(void);
void gcd_activity(uint64_t);
uint64_t gcd_last_input(void);
void gcd_session(int, uint64_t);
int gcd_run(const char *, int);
int gcd_view_init(int);
int gcd_copy_document(int, unsigned char *, uint64_t, const char *);
int gcd_view(int, const unsigned char *, uint64_t, uint32_t, uint32_t);
void gcd_emit(const char *, int, int, int);
int gcd_pending_lock(void);
int gcd_lock_cause(void);
int gcd_prompt(const char *, const char *, int, unsigned char *, const char *);
int gcd_pattern(int, const char *, unsigned char *);
char **gcd_pick(int, const char *);
