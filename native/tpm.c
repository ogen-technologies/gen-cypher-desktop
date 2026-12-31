// Narrow ESAPI adapter. No persistent handles or hierarchy changes.
#include <tss2/tss2_esys.h>
#include <tss2/tss2_mu.h>
#include <tss2/tss2_tctildr.h>
#include <string.h>

#define NONE ESYS_TR_NONE
#define TRY(expr)                                                                                      \
    do {                                                                                               \
        if ((expr) != TSS2_RC_SUCCESS)                                                                 \
            goto done;                                                                                 \
    } while (0)
#define STORAGE (TPMA_OBJECT_FIXEDTPM | TPMA_OBJECT_FIXEDPARENT | TPMA_OBJECT_USERWITHAUTH)
#define AES_CFB {.algorithm = TPM2_ALG_AES, .keyBits.aes = 128, .mode.aes = TPM2_ALG_CFB}

int gcd_tpm(const char *device, int create, const unsigned char auth[32], unsigned char secret[32],
            unsigned char *blob, size_t capacity) {
    ESYS_CONTEXT *ctx = NULL;
    TSS2_TCTI_CONTEXT *io = NULL;
    ESYS_TR parent = NONE, session = NONE, child = NONE;
    TPM2B_PRIVATE *priv = NULL, parsed_priv = {0};
    TPM2B_PUBLIC *pub = NULL, parsed_pub = {0};
    TPM2B_SENSITIVE_DATA *clear = NULL;
    TPM2B_SENSITIVE_CREATE sensitive = {0};
    TPM2B_DATA outside = {0};
    TPML_PCR_SELECTION pcrs = {0};
    TPM2B_PUBLIC root = {.publicArea = {.type = TPM2_ALG_ECC,
                                        .nameAlg = TPM2_ALG_SHA256,
                                        .objectAttributes = STORAGE | TPMA_OBJECT_SENSITIVEDATAORIGIN |
                                                            TPMA_OBJECT_RESTRICTED |
                                                            TPMA_OBJECT_DECRYPT | TPMA_OBJECT_NODA,
                                        .parameters.eccDetail = {.symmetric = AES_CFB,
                                                                 .scheme.scheme = TPM2_ALG_NULL,
                                                                 .curveID = TPM2_ECC_NIST_P256,
                                                                 .kdf.scheme = TPM2_ALG_NULL}}};
    TPM2B_PUBLIC tmpl = {.publicArea = {.type = TPM2_ALG_KEYEDHASH,
                                        .nameAlg = TPM2_ALG_SHA256,
                                        .objectAttributes = STORAGE,
                                        .parameters.keyedHashDetail.scheme.scheme = TPM2_ALG_NULL}};
    TPMT_SYM_DEF sym = AES_CFB;
    size_t off = 0;
    int result = -1;
    TRY(Tss2_TctiLdr_Initialize(device, &io));
    TRY(Esys_Initialize(&ctx, io, NULL));
    if (!strncmp(device, "libtpms:", 8))
        (void)Esys_Startup(ctx, TPM2_SU_CLEAR);
    TRY(Esys_CreatePrimary(ctx, ESYS_TR_RH_OWNER, ESYS_TR_PASSWORD, NONE, NONE, &sensitive, &root,
                           &outside, &pcrs, &parent, NULL, NULL, NULL, NULL));
    TRY(Esys_StartAuthSession(ctx, parent, NONE, NONE, NONE, NONE, NULL, TPM2_SE_HMAC, &sym,
                              TPM2_ALG_SHA256, &session));
    sensitive.sensitive.userAuth.size = 32;
    memcpy(sensitive.sensitive.userAuth.buffer, auth, 32);
    if (create) {
        sensitive.sensitive.data.size = 32;
        memcpy(sensitive.sensitive.data.buffer, secret, 32);
        TRY(Esys_TRSess_SetAttributes(ctx, session, TPMA_SESSION_DECRYPT | TPMA_SESSION_CONTINUESESSION,
                                      0xff));
        TRY(Esys_Create(ctx, parent, session, NONE, NONE, &sensitive, &tmpl, &outside, &pcrs, &priv,
                        &pub, NULL, NULL, NULL));
        TRY(Tss2_MU_TPM2B_PUBLIC_Marshal(pub, blob, capacity, &off));
        TRY(Tss2_MU_TPM2B_PRIVATE_Marshal(priv, blob, capacity, &off));
        result = (int)off;
    } else {
        TRY(Tss2_MU_TPM2B_PUBLIC_Unmarshal(blob, capacity, &off, &parsed_pub));
        TRY(Tss2_MU_TPM2B_PRIVATE_Unmarshal(blob, capacity, &off, &parsed_priv));
        if (off != capacity || parsed_pub.publicArea.type != TPM2_ALG_KEYEDHASH ||
            parsed_pub.publicArea.objectAttributes != STORAGE)
            goto done;
        TRY(Esys_Load(ctx, parent, ESYS_TR_PASSWORD, NONE, NONE, &parsed_priv, &parsed_pub, &child));
        TRY(Esys_TR_SetAuth(ctx, child, &sensitive.sensitive.userAuth));
        TRY(Esys_TRSess_SetAttributes(ctx, session, TPMA_SESSION_ENCRYPT | TPMA_SESSION_CONTINUESESSION,
                                      0xff));
        TRY(Esys_Unseal(ctx, child, session, NONE, NONE, &clear));
        if (clear->size != 32)
            goto done;
        memcpy(secret, clear->buffer, 32);
        result = 0;
    }
done:
    explicit_bzero(&sensitive, sizeof sensitive);
    if (clear) {
        explicit_bzero(clear, sizeof *clear);
        Esys_Free(clear);
    }
    Esys_Free(pub);
    Esys_Free(priv);
    if (child != NONE)
        Esys_FlushContext(ctx, child);
    if (session != NONE)
        Esys_FlushContext(ctx, session);
    if (parent != NONE)
        Esys_FlushContext(ctx, parent);
    Esys_Finalize(&ctx);
    Tss2_TctiLdr_Finalize(&io);
    return result;
}
