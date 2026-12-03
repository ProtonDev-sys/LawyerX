//! Runs an ONNX model with Windows ML (Windows.AI.MachineLearning, inbox since Windows 10
//! 1809): what ShareX's Background remover does with ONNX Runtime, without shipping it.
//!
//! A session is kept per model file, size, write time and device, as ShareX keeps its
//! InferenceSession (BackgroundRemovalService.cs GetOrCreateSession).

use windows::core::{Interface, HSTRING};
use windows::AI::MachineLearning::{LearningModel, LearningModelBinding, LearningModelDevice, LearningModelDeviceKind, LearningModelSession, TensorFeatureDescriptor, TensorFloat};

/// ShareX's BackgroundRemovalDevice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    Auto,
    Gpu,
    Cpu,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Key {
    path: std::path::PathBuf,
    len: u64,
    modified: Option<std::time::SystemTime>,
    device: Device,
}

/// A loaded model, ready to run.
pub struct Model {
    key: Key,
    session: LearningModelSession,
    input: HSTRING,
    output: HSTRING,
    /// The first input's shape; free dimensions read as -1.
    pub input_shape: Vec<i64>,
    /// "GPU", "CPU" or "CPU (GPU unavailable)", as ShareX names the execution device.
    pub device_name: String,
}

/// The first output tensor and its shape.
pub struct Output {
    pub shape: Vec<i64>,
    pub values: Vec<f32>,
}

fn err(e: windows::core::Error) -> String {
    let m = e.message();
    if m.is_empty() {
        format!("{:#010x}", e.code().0)
    } else {
        m.trim().to_string()
    }
}

fn key_of(path: &std::path::Path, device: Device) -> Key {
    let meta = std::fs::metadata(path).ok();
    Key { path: path.to_path_buf(), len: meta.as_ref().map(|m| m.len()).unwrap_or(0), modified: meta.and_then(|m| m.modified().ok()), device }
}

/// Makes sure the calling thread can use WinRT (a worker thread has not joined an apartment).
fn init_thread() {
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}

impl Model {
    /// Loads `path` for `device`, or keeps `cached` when it is the same model on the same device.
    pub fn load(cached: Option<Model>, path: &std::path::Path, device: Device) -> Result<(Model, bool), String> {
        init_thread();
        let key = key_of(path, device);
        if let Some(m) = cached.filter(|m| m.key == key) {
            return Ok((m, true));
        }
        if !path.is_file() {
            return Err("The background removal model file is missing.".into());
        }
        let model = LearningModel::LoadFromFilePath(&HSTRING::from(path.as_os_str())).map_err(err)?;
        let inputs = model.InputFeatures().map_err(err)?;
        let outputs = model.OutputFeatures().map_err(err)?;
        if inputs.Size().map_err(err)? == 0 {
            return Err("The ONNX model does not expose an input tensor.".into());
        }
        if outputs.Size().map_err(err)? == 0 {
            return Err("The ONNX model did not return a usable output tensor.".into());
        }
        let input = inputs.GetAt(0).map_err(err)?;
        let output = outputs.GetAt(0).map_err(err)?;
        let input_shape: Vec<i64> = match input.cast::<TensorFeatureDescriptor>() {
            Ok(t) => {
                let s = t.Shape().map_err(err)?;
                (0..s.Size().map_err(err)?).map(|i| s.GetAt(i).unwrap_or(-1)).collect()
            }
            Err(_) => Vec::new(),
        };
        let make = |kind: LearningModelDeviceKind| -> Result<LearningModelSession, String> {
            let d = LearningModelDevice::Create(kind).map_err(err)?;
            LearningModelSession::CreateFromModelOnDevice(&model, &d).map_err(err)
        };
        // Auto tries the GPU and falls back to the CPU (BackgroundRemovalService.cs CreateSession).
        let (session, device_name) = match device {
            Device::Cpu => (make(LearningModelDeviceKind::Cpu)?, "CPU".to_string()),
            Device::Gpu => (make(LearningModelDeviceKind::DirectXHighPerformance)?, "GPU".to_string()),
            Device::Auto => match make(LearningModelDeviceKind::DirectXHighPerformance) {
                Ok(s) => (s, "GPU".to_string()),
                Err(e) => {
                    log::info!("Windows ML: no GPU session ({e}); using the CPU");
                    (make(LearningModelDeviceKind::Cpu)?, "CPU (GPU unavailable)".to_string())
                }
            },
        };
        Ok((Model { key, session, input: input.Name().map_err(err)?, output: output.Name().map_err(err)?, input_shape, device_name }, false))
    }

    /// Runs the model on one float tensor and returns its first output.
    pub fn run(&self, shape: &[i64], data: &[f32]) -> Result<Output, String> {
        init_thread();
        let tensor = TensorFloat::CreateFromShapeArrayAndDataArray(shape, data).map_err(err)?;
        let binding = LearningModelBinding::CreateFromSession(&self.session).map_err(err)?;
        binding.Bind(&self.input, &tensor).map_err(err)?;
        let result = self.session.Evaluate(&binding, &HSTRING::from("lx")).map_err(err)?;
        if !result.Succeeded().map_err(err)? {
            return Err(format!("The model could not run ({:#010x}).", result.ErrorStatus().unwrap_or(0)));
        }
        let out = result.Outputs().map_err(err)?.Lookup(&self.output).map_err(err)?;
        let t: TensorFloat = out.cast().map_err(|_| "The ONNX model did not return a usable output tensor.".to_string())?;
        let s = t.Shape().map_err(err)?;
        let shape: Vec<i64> = (0..s.Size().map_err(err)?).map(|i| s.GetAt(i).unwrap_or(0)).collect();
        let v = t.GetAsVectorView().map_err(err)?;
        let n = v.Size().map_err(err)? as usize;
        let mut values = vec![0f32; n];
        let got = v.GetMany(0, &mut values).map_err(err)? as usize;
        values.truncate(got);
        Ok(Output { shape, values })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs a real background removal model when one is on this PC (rembg's u2netp), so the
    /// Windows ML path is proven on real files rather than assumed. Skipped otherwise.
    #[test]
    fn runs_a_real_model_when_present() {
        let Some(home) = std::env::var_os("USERPROFILE") else { return };
        let path = std::path::Path::new(&home).join(".rembg/models/u2netp/u2netp.onnx");
        if !path.is_file() {
            eprintln!("no model at {path:?}; skipped");
            return;
        }
        let (m, cached) = Model::load(None, &path, Device::Cpu).expect("model loads");
        assert!(!cached);
        eprintln!("input shape {:?} on {}", m.input_shape, m.device_name);
        let dims: Vec<i64> = m.input_shape.iter().map(|&d| if d > 0 { d } else { 1 }).collect();
        let n: i64 = dims.iter().product();
        let out = m.run(&dims, &vec![0.1f32; n as usize]).expect("model runs");
        eprintln!("output shape {:?}, {} values", out.shape, out.values.len());
        assert!(!out.values.is_empty());
        let (m, cached) = Model::load(Some(m), &path, Device::Cpu).unwrap();
        assert!(cached);
        drop(m);
    }

    /// Every device and every model on this PC (u2netp, BiRefNet lite), reported rather than
    /// asserted: what LawyerX can claim about the inbox Windows ML. `--nocapture` shows it.
    #[test]
    #[ignore = "slow: several minutes for BiRefNet; run with --ignored --nocapture"]
    fn report_devices_and_models() {
        let Some(home) = std::env::var_os("USERPROFILE") else { return };
        let home = std::path::Path::new(&home);
        for rel in [".rembg/models/u2netp/u2netp.onnx", ".rembg/models/birefnet-general-lite/birefnet-general-lite.onnx"] {
            let path = home.join(rel);
            if !path.is_file() {
                continue;
            }
            for device in [Device::Auto, Device::Gpu, Device::Cpu] {
                let t = std::time::Instant::now();
                let out = Model::load(None, &path, device).and_then(|(m, _)| {
                    let dims: Vec<i64> = m.input_shape.iter().enumerate().map(|(i, &d)| if d > 0 { d } else if i == 1 { 3 } else if i == 0 { 1 } else { 1024 }).collect();
                    let n: i64 = dims.iter().product();
                    let o = m.run(&dims, &vec![0.1f32; n as usize])?;
                    Ok(format!("ok on {}: in {:?} out {:?}", m.device_name, dims, o.shape))
                });
                eprintln!("{} {device:?}: {} ({} ms)", path.file_name().unwrap().to_string_lossy(), out.unwrap_or_else(|e| format!("FAILED: {e}")), t.elapsed().as_millis());
            }
        }
    }
}
