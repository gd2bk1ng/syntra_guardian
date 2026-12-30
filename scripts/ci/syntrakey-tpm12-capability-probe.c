/*
 * SyntraKey TPM 1.2 read-only capability inventory.
 *
 * This program issues only Tspi_TPM_GetCapability requests for four TSS 1.2
 * properties. It does not start tcsd, provision counters, or access NV data.
 * Run only against an already-running local TrouSerS daemon and bound it with
 * an external timeout (for example: timeout 5s <program>).
 */

#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include <tss/platform.h>
#include <tss/tss_typedef.h>
#include <tss/tss_structs.h>
#include <tss/tss_defines.h>
#include <tss/tspi.h>

#ifndef TSS_TPMCAP_PROP_COUNTERS
#error "TSS 1.2 monotonic-counter capability constants are unavailable"
#endif
#ifndef TSS_TPMCAP_PROP_MAXCOUNTERS
#error "TSS 1.2 maximum-counter capability constant is unavailable"
#endif
#ifndef TSS_TPMCAP_PROP_ACTIVECOUNTER
#error "TSS 1.2 active-counter capability constant is unavailable"
#endif
#ifndef TSS_TPMCAP_PROP_MIN_COUNTER
#error "TSS 1.2 minimum-counter-interval capability constant is unavailable"
#endif

struct capability_query {
    const char *name;
    UINT32 subcapability;
};

static const struct capability_query queries[] = {
    {"available_counters", TSS_TPMCAP_PROP_COUNTERS},
    {"maximum_counters", TSS_TPMCAP_PROP_MAXCOUNTERS},
    {"active_counter_id", TSS_TPMCAP_PROP_ACTIVECOUNTER},
    {"minimum_increment_interval_tenths_seconds", TSS_TPMCAP_PROP_MIN_COUNTER},
};

static void print_tss_error(const char *operation, TSS_RESULT result)
{
    fprintf(stderr, "%s_status=tss-error code=0x%08" PRIx32 "\n",
            operation, (uint32_t)result);
}

static int free_response(TSS_HCONTEXT context, BYTE *response,
                         const char *query_name)
{
    TSS_RESULT result;

    if (response == NULL) {
        return 0;
    }

    result = Tspi_Context_FreeMemory(context, response);
    if (result != TSS_SUCCESS) {
        print_tss_error("Tspi_Context_FreeMemory", result);
        fprintf(stderr, "memory_release_query=%s\n", query_name);
        return -1;
    }

    return 0;
}

static int query_uint32(TSS_HCONTEXT context, TSS_HTPM tpm,
                        const struct capability_query *query,
                        UINT32 *value)
{
    UINT32 response_length = 0;
    UINT32 subcapability = query->subcapability;
    BYTE *response = NULL;
    TSS_RESULT result;

    /*
     * The TSP accepts the sub-capability as a native TSS UINT32 byte buffer.
     * TrouSerS converts it to TPM wire order internally before calling TCS.
     * memcpy avoids relying on BYTE-array alignment.
     */
    /* A UINT32 local also guarantees the alignment expected by the TSP ABI. */

    result = Tspi_TPM_GetCapability(
        tpm,
        TSS_TPMCAP_PROPERTY,
        (UINT32)sizeof(subcapability),
        (BYTE *)&subcapability,
        &response_length,
        &response);

    if (result != TSS_SUCCESS) {
        print_tss_error(query->name, result);
        (void)free_response(context, response, query->name);
        return -1;
    }

    if (response == NULL || response_length != (UINT32)sizeof(*value)) {
        fprintf(stderr,
                "%s_status=invalid-response length=%" PRIu32 "\n",
                query->name, response_length);
        (void)free_response(context, response, query->name);
        return -1;
    }

    /*
     * TrouSerS normalizes TPM UINT32 response properties to host byte order
     * before returning from Tspi_TPM_GetCapability. memcpy avoids assuming
     * that the returned allocation is aligned for UINT32.
     */
    memcpy(value, response, sizeof(*value));

    if (free_response(context, response, query->name) != 0) {
        return -1;
    }

    return 0;
}

static void print_usage(const char *program)
{
    printf("Usage: %s\n", program);
    printf("Read-only TPM 1.2 monotonic-counter capability inventory.\n");
    printf("Requires an already-running local tcsd; never starts the daemon.\n");
}

int main(int argc, char **argv)
{
    TSS_HCONTEXT context = 0;
    TSS_HTPM tpm = 0;
    TSS_RESULT result;
    int exit_code = 0;
    size_t index;

    if (argc == 2 && strcmp(argv[1], "--help") == 0) {
        print_usage(argv[0]);
        return 0;
    }
    if (argc != 1) {
        print_usage(argv[0]);
        return 2;
    }

    puts("SyntraKey TPM 1.2 read-only capability inventory");
    puts("Mode: READ ONLY — Tspi_TPM_GetCapability only");
    puts("Daemon: must already be running locally; no service activation");

    result = Tspi_Context_Create(&context);
    if (result != TSS_SUCCESS) {
        print_tss_error("Tspi_Context_Create", result);
        return 1;
    }

    result = Tspi_Context_Connect(context, NULL);
    if (result != TSS_SUCCESS) {
        print_tss_error("Tspi_Context_Connect", result);
        exit_code = 1;
        goto cleanup;
    }

    result = Tspi_Context_GetTpmObject(context, &tpm);
    if (result != TSS_SUCCESS) {
        print_tss_error("Tspi_Context_GetTpmObject", result);
        exit_code = 1;
        goto cleanup;
    }

    for (index = 0; index < (sizeof(queries) / sizeof(queries[0])); index++) {
        UINT32 value = 0;

        if (query_uint32(context, tpm, &queries[index], &value) != 0) {
            exit_code = 1;
            continue;
        }

        if (queries[index].subcapability == TSS_TPMCAP_PROP_ACTIVECOUNTER &&
            value == UINT32_MAX) {
            printf("%s=none\n", queries[index].name);
        } else {
            printf("%s=%" PRIu32 "\n", queries[index].name, value);
        }
    }

cleanup:
    result = Tspi_Context_Close(context);
    if (result != TSS_SUCCESS) {
        print_tss_error("Tspi_Context_Close", result);
        exit_code = 1;
    }

    return exit_code;
}
