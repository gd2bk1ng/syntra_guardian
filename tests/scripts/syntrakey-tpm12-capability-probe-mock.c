#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <tss/platform.h>
#include <tss/tss_typedef.h>
#include <tss/tss_structs.h>
#include <tss/tss_defines.h>
#include <tss/tspi.h>

static FILE *mock_log(void)
{
    const char *path = getenv("SYNTRAKEY_TSS_MOCK_LOG");
    return path == NULL ? NULL : fopen(path, "a");
}

static void record_call(const char *call)
{
    FILE *log = mock_log();
    if (log != NULL) {
        (void)fprintf(log, "%s\n", call);
        (void)fclose(log);
    }
}

TSS_RESULT Tspi_Context_Create(TSS_HCONTEXT *context)
{
    record_call("context_create");
    if (context == NULL) {
        return (TSS_RESULT)1U;
    }
    *context = (TSS_HCONTEXT)1U;
    return TSS_SUCCESS;
}

TSS_RESULT Tspi_Context_Connect(TSS_HCONTEXT context, TSS_UNICODE *destination)
{
    record_call(destination == NULL ? "context_connect_local" : "context_connect_remote");
    return context == (TSS_HCONTEXT)1U && destination == NULL
               ? TSS_SUCCESS
               : (TSS_RESULT)1U;
}

TSS_RESULT Tspi_Context_GetTpmObject(TSS_HCONTEXT context, TSS_HTPM *tpm)
{
    record_call("context_get_tpm_object");
    if (context != (TSS_HCONTEXT)1U || tpm == NULL) {
        return (TSS_RESULT)1U;
    }
    *tpm = (TSS_HTPM)2U;
    return TSS_SUCCESS;
}

TSS_RESULT Tspi_TPM_GetCapability(TSS_HTPM tpm, TSS_FLAG capability_area,
                                  UINT32 subcapability_length, BYTE *subcapability,
                                  UINT32 *response_length, BYTE **response)
{
    UINT32 subcap = 0;
    UINT32 value = 0;
    char call[64];
    const char *fail_subcap;

    if (tpm != (TSS_HTPM)2U || capability_area != TSS_TPMCAP_PROPERTY ||
        subcapability_length != sizeof(subcap) || subcapability == NULL ||
        response_length == NULL || response == NULL) {
        record_call("get_capability_invalid_arguments");
        return (TSS_RESULT)1U;
    }

    /* Validate/decode the TPM wire-format sub-capability as big-endian. */
    subcap = ((UINT32)subcapability[0] << 24U) |
             ((UINT32)subcapability[1] << 16U) |
             ((UINT32)subcapability[2] << 8U) |
             (UINT32)subcapability[3];
    (void)snprintf(call, sizeof(call), "get_capability:%08x", subcap);
    record_call(call);

    fail_subcap = getenv("SYNTRAKEY_TSS_MOCK_FAIL_SUBCAP");
    if (fail_subcap != NULL && strtoul(fail_subcap, NULL, 16) == subcap) {
        *response_length = 0;
        *response = NULL;
        return (TSS_RESULT)1U;
    }

    switch (subcap) {
    case TSS_TPMCAP_PROP_COUNTERS:
        value = 0x01020304U;
        break;
    case TSS_TPMCAP_PROP_MAXCOUNTERS:
        value = 0x04030201U;
        break;
    case TSS_TPMCAP_PROP_ACTIVECOUNTER:
        value = UINT32_MAX;
        break;
    case TSS_TPMCAP_PROP_MIN_COUNTER:
        value = 0x00000032U;
        break;
    default:
        return (TSS_RESULT)1U;
    }

    *response = malloc(sizeof(value));
    if (*response == NULL) {
        *response_length = 0;
        return (TSS_RESULT)1U;
    }

    /* Model the TPM's serialized big-endian UINT32 response. */
    (*response)[0] = (BYTE)((value >> 24U) & 0xffU);
    (*response)[1] = (BYTE)((value >> 16U) & 0xffU);
    (*response)[2] = (BYTE)((value >> 8U) & 0xffU);
    (*response)[3] = (BYTE)(value & 0xffU);
    *response_length = (UINT32)sizeof(value);
    return TSS_SUCCESS;
}

TSS_RESULT Tspi_Context_FreeMemory(TSS_HCONTEXT context, BYTE *memory)
{
    record_call("context_free_memory");
    if (context != (TSS_HCONTEXT)1U) {
        return (TSS_RESULT)1U;
    }
    free(memory);
    return TSS_SUCCESS;
}

TSS_RESULT Tspi_Context_Close(TSS_HCONTEXT context)
{
    record_call("context_close");
    return context == (TSS_HCONTEXT)1U ? TSS_SUCCESS : (TSS_RESULT)1U;
}
