use super::*;

#[test]
fn a_device_is_a_name_or_a_size() {
    let phone = Device {
        width: 390,
        height: 844,
        scale: 3.0,
        touch: true,
    };
    let tablet = Device {
        width: 820,
        height: 1180,
        scale: 2.0,
        touch: true,
    };
    let plain = Device {
        width: 1280,
        height: 720,
        scale: 2.0,
        touch: false,
    };
    assert_eq!("phone".parse(), Ok(phone));
    assert_eq!("tablet".parse(), Ok(tablet));
    assert_eq!("1280x720".parse(), Ok(plain));
    assert_eq!("1280X720".parse(), Ok(plain));
    for wrong in [
        "", "watch", "x", "0x100", "100x0", "100", "-5x10", "1e3x5", "49x50", "5001x700",
    ] {
        assert_eq!(
            wrong.parse::<Device>(),
            Err(
                "a device is phone, tablet, a size such as 1280x720 (50 to 5000 each), or off"
                    .to_string()
            ),
            "{wrong}"
        );
    }
}
