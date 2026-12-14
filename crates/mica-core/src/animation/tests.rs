use super::*;
fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}
#[test]
fn retarget_preserves_value_and_velocity_for_all_damping_regimes() {
    for ratio in [0.45, 1., 1.9] {
        let now = Instant::now();
        let later = now + ms(83);
        let spec = Transition::spring(Spring::new(3., ratio));
        let mut a = Animated::new([0., 2.]);
        a.retarget(now, [100., -2.], spec);
        let (x, v) = a.state(later);
        assert!(x[0] > 0. && v[0] > 0.);
        a.retarget(later, [10., 20.], spec);
        let (x2, v2) = a.state(later);
        assert!(x.combine(1., x2, -1.).norm() < 0.0001);
        assert!(v.combine(1., v2, -1.).norm() < 0.001);
        assert_eq!(a.sample(now + ms(8000)), Sample::end([10., 20.]));
    }
}
#[test]
fn bezier_solves_time_and_tween_finishes_at_duration() {
    let mut a = Animated::new(0.);
    let now = Instant::now();
    a.retarget(
        now,
        1.,
        Transition::tween(ms(100), Easing::CubicBezier(0., 0., 0., 1.)).delay(ms(50)),
    );
    assert_eq!(a.sample(now + ms(50)).value, 0.);
    assert!((a.sample(now + ms(100)).value - Easing::Control.sample(0.5)).abs() < 0.0001);
    assert_eq!(a.sample(now + ms(150)), Sample::end(1.));
    a.retarget(
        now + ms(160),
        0.,
        Transition::tween(Duration::ZERO, Easing::Linear),
    );
    assert_eq!(a.sample(now + ms(160)), Sample::end(0.));
}
#[test]
fn alternate_tracks_hold_the_right_endpoint() {
    let k = Keyframes::new(1.)
        .at(ms(25), 4., Easing::Linear)
        .at(ms(100), 2., Easing::Linear)
        .delay(ms(10))
        .direction(Direction::Alternate)
        .iterations(2);
    assert_eq!(k.sample(ms(0)).value, 1.);
    assert_eq!(k.sample(ms(35)).value, 4.);
    assert_eq!(k.sample(ms(110)).value, 2.);
    assert_eq!(k.sample(ms(185)).value, 4.);
    assert_eq!(k.sample(ms(210)), Sample::end(1.));
    assert_eq!(k.forever().sample(ms(123410)).value, 1.);
}
