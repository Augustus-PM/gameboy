use gb_core::GameBoy;
use jni::EnvUnowned;
use jni::errors::{Result, ThrowRuntimeExAndDefault};
use jni::objects::{JByteArray, JIntArray, JObject, JShortArray};
use jni::sys::{jint, jlong};

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_gb_emu_Core_create(
    mut env: EnvUnowned,
    _this: JObject,
    rom: JByteArray,
    save: JByteArray,
    sample_rate: jint,
) -> jlong {
    env.with_env(|env| -> Result<jlong> {
        let rom = env.convert_byte_array(&rom)?;
        let save = env.convert_byte_array(&save)?;
        let gb = GameBoy::new(rom, &save, sample_rate as u32);
        Ok(gb.map_or(0, |gb| Box::into_raw(Box::new(gb)) as jlong))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_gb_emu_Core_runFrame(
    mut env: EnvUnowned,
    _this: JObject,
    handle: jlong,
    buttons: jint,
    pixels: JIntArray,
    audio: JShortArray,
) -> jint {
    env.with_env(|env| -> Result<jint> {
        let gb = unsafe { &mut *(handle as *mut GameBoy) };
        gb.run_frame(buttons as u8);
        let frame: Vec<jint> = gb.frame().iter().map(|&p| p as jint).collect();
        pixels.set_region(env, 0, &frame)?;
        let samples = gb.take_audio();
        audio.set_region(env, 0, &samples)?;
        Ok(samples.len() as jint)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_gb_emu_Core_saveData<'local>(
    mut env: EnvUnowned<'local>,
    _this: JObject<'local>,
    handle: jlong,
) -> JByteArray<'local> {
    env.with_env(|env| -> Result<JByteArray<'local>> {
        let gb = unsafe { &*(handle as *const GameBoy) };
        env.byte_array_from_slice(&gb.save_data())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_gb_emu_Core_destroy(
    mut env: EnvUnowned,
    _this: JObject,
    handle: jlong,
) {
    env.with_env(|_| -> Result<()> {
        drop(unsafe { Box::from_raw(handle as *mut GameBoy) });
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}
