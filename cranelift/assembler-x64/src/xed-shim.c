// A minimal C interface to work with XED. This avoids the need to define XED
// constants in Rust, deal with bindgen, etc. We're already building XED anyway
// so building a small C shim shouldn't be too harmful.

#include "xed-interface.h"
#include <stddef.h>

void cranelift_xed_tables_init(void) { xed_tables_init(); }

const char *cranelift_xed_decode_intel(const uint8_t *bytes, unsigned int len,
                                       char *buf, int buf_len) {
  xed_decoded_inst_t inst;
  xed_decoded_inst_zero(&inst);
  xed_decoded_inst_set_mode(&inst, XED_MACHINE_MODE_LONG_64,
                            XED_ADDRESS_WIDTH_64b);
  // Decode as a CPU supporting every ISA extension.
  xed_decoded_inst_set_input_chip(&inst, XED_CHIP_ALL);

  xed_error_enum_t error = xed_decode(&inst, bytes, len);
  if (error != XED_ERROR_NONE)
    return xed_error_enum_t2str(error);

  // XED must consume exactly this one instruction; a shorter length means
  // trailing bytes were not part of the instruction.
  if (xed_decoded_inst_get_length(&inst) != len) {
    return "xed did not consume all bytes";
  }

  if (!xed_format_context(XED_SYNTAX_INTEL, &inst, buf, buf_len, 0, NULL,
                          NULL)) {
    return "xed failed to format instruction";
  }
  return NULL;
}
