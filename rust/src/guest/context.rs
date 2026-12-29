include!("context/create.rs");
#[no_mangle]
pub unsafe extern "C" fn gb_context_set_host_configuration_service(
    ctx: *mut GBContext,
    contract: *const GBHostConfigurationContract,
    path: *const ::core::ffi::c_char,
) {
    if ctx.is_null() {
        return;
    }
    (*ctx).host_configuration_contract = if !contract.is_null() {
        *contract
    } else {
        GBHostConfigurationContract {
            abi_version: 0,
            schema: ::core::ptr::null::<::core::ffi::c_char>(),
            schema_version: 0,
            policy_id: ::core::ptr::null::<::core::ffi::c_char>(),
            offset_minimum: 0,
            offset_maximum: 0,
            value_minimum: 0,
            value_maximum: 0,
        }
    };
    (*ctx).host_configuration_path = if !path.is_null() && *path.add(0) as i32 != '\0' as i32 {
        path
    } else {
        ::core::ptr::null::<::core::ffi::c_char>()
    };
}
#[no_mangle]
pub unsafe extern "C" fn gb_context_destroy(ctx: *mut GBContext) {
    if ctx.is_null() {
        return;
    }
    gbrt_port_detach(ctx);
    gbrt_data_mod_unload(ctx);
    if !(*ctx).eram.is_null()
        && (*ctx).callbacks.save_battery_ram.is_some()
        && !(*ctx).persistence_load_failed
    {
        gb_context_save_ram(ctx);
    } else if (*ctx).persistence_load_failed {
        fprintf(
            stderr,
            b"[GBRT] Automatic persistence save suppressed because persisted data was rejected during load\n\0"
                as *const u8 as *const ::core::ffi::c_char,
        );
    }
    if !(*ctx).trace_file.is_null() {
        fclose((*ctx).trace_file as *mut ::core::ffi::c_void);
    }
    if !(*ctx).ppu_trace_file.is_null() {
        fclose((*ctx).ppu_trace_file as *mut ::core::ffi::c_void);
    }
    if (*ctx).wram != &raw mut local_wram as *mut u8 {
        free((*ctx).wram as *mut ::core::ffi::c_void);
    }
    free((*ctx).vram as *mut ::core::ffi::c_void);
    free((*ctx).oam as *mut ::core::ffi::c_void);
    free((*ctx).hram as *mut ::core::ffi::c_void);
    free((*ctx).io as *mut ::core::ffi::c_void);
    if !(*ctx).eram.is_null() {
        free((*ctx).eram as *mut ::core::ffi::c_void);
    }
    if (*ctx).ppu == &raw mut local_ppu as *mut ::core::ffi::c_void {
        leased_ppu = false;
    } else if !(*ctx).ppu.is_null() {
        free((*ctx).ppu);
    }
    if !(*ctx).apu.is_null() {
        gb_audio_destroy((*ctx).apu);
    }
    free(ctx as *mut ::core::ffi::c_void);
}
include!("context/reset.rs");
include!("context/boot.rs");
include!("context/cartridge.rs");
