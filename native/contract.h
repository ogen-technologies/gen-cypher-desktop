#pragma once
#include <stdint.h>
// Numeric values are also read by build.rs for the Rust side of the ABI.
#define GCD_PASSWORD_MAX 1024
#define GCD_INTENT_MAX 32768
#define GCD_CONTROL_BYTES 12
#define GCD_VIEWER_INPUT 0
#define GCD_VIEWER_LOCK 1
#define GCD_VIEWER_ALIVE 2
#define GCD_PROMPT_CONFIRM 0
#define GCD_PROMPT_UNLOCK 1
#define GCD_PROMPT_NEW 2
#define GCD_PROMPT_DELETE 3
#define GCD_PROMPT_REPLACE 4
#define GCD_PICK_ADD 0
#define GCD_PICK_IMPORT 1
#define GCD_PICK_COPY 2
#define GCD_PICK_EXPORT 3
#define GCD_PICK_LINK 4
#define GCD_PICK_SAVE_PROFILE 5
#define GCD_PICK_OPEN_PROFILE 6
#define GCD_PICK_TEST 7
#define GCD_PICK_RESTORE 8
#define GCD_IDLE_SECONDS 300

void gcd_request(const char *, const char **);
void gcd_tick(void);
int gcd_view_init(int);
int gcd_view(int, const unsigned char *, uint64_t, uint32_t, uint32_t);
void gcd_emit(const char *, int, int, int);
int gcd_pending_lock(void);
int gcd_prompt(const char *, const char *, int, unsigned char *);
int gcd_pattern(int, const char *, unsigned char *);
char **gcd_pick(int, const char *);
