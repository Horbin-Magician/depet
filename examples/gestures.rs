//! Rebuild the illustrated reference with the same shapes as the desktop app.
//! cargo run --locked --example gestures -- docs/gestures.svg
#[path = "../src/geometry.rs"]
mod geometry;
#[path = "../src/rig.rs"]
mod rig;

use depet::{
    behavior::{Action, Pet},
    config::Mode,
    physics::World,
};
use geometry::{Frame, Mask, RIM, SIDE};
use rig::Rig;
use std::fmt::Write;

fn draw(svg: &mut String, frame: Frame, x: f32, y: f32, scale: f32) {
    // The reference should catch a newly clipped paw or ear during a redesign.
    let mask = Mask::new(&frame, 2.);
    assert!(
        mask.points
            .iter()
            .flatten()
            .all(|&v| v >= 0 && v as f32 <= SIDE * 2.)
    );
    writeln!(svg, r#"<g transform="translate({x} {y}) scale({scale})">"#).unwrap();
    let mut fills = String::new();
    let mut outline = String::new();
    for (i, shape) in frame.parts.iter().chain(&frame.details).enumerate() {
        let mut path = String::from("M");
        for [px, py] in &shape.points {
            write!(path, "{px:.1},{py:.1} ").unwrap();
        }
        path.push('Z');
        if i < frame.parts.len() {
            outline.push_str(&path);
        }
        writeln!(fills, r##"<path fill="#{:06x}" d="{path}"/>"##, shape.color).unwrap();
    }
    writeln!(svg, r##"<path fill="none" stroke="#fff8e9" stroke-width="{}" stroke-linejoin="round" d="{outline}"/>{fills}</g>"##, 2. * RIM).unwrap();
}

// Freeze a representative point in each gesture. Time is independent of the OS.
fn pose(action: Action, elapsed: f32, gaze: [f32; 2]) -> Frame {
    let world = World {
        width: 1000.,
        height: 600.,
    };
    let mut pet = Pet::new(world, 500., Mode::Stay, 1);
    let mut rig = Rig::default();
    pet.action = action;
    pet.gaze = gaze;
    for i in 1..=30 {
        pet.elapsed = (elapsed - (30 - i) as f32 / 60.).max(0.);
        pet.age = 0.6 + pet.elapsed;
        rig.update(&pet, 1. / 60.);
    }
    Frame::pose(&rig)
}

fn main() -> std::io::Result<()> {
    let output = std::env::args_os().nth(1).expect("Output SVG path");
    let mut svg = String::from(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1040" height="622" viewBox="0 0 1040 622" role="img" aria-labelledby="title desc">
<title id="title">DePet · 和小黑猫玩一会儿</title>
<desc id="desc">用鼠标靠近、单击、抚摸、拖动或双击猫身。右键可以打滚、抛毛线球或睡一会儿。</desc>
<rect width="1040" height="622" fill="#202130" rx="24"/>
<g font-family="Microsoft YaHei UI, Microsoft YaHei, sans-serif" fill="#fff8e9">
<text x="42" y="55" fill="#ffcb68" font-size="30" font-weight="bold">DePet</text>
<text x="158" y="54" font-size="26" font-weight="bold">和小黑猫玩一会儿</text>
<text x="998" y="52" font-size="17" text-anchor="end" fill="#cdcde1">右键猫身可选择打滚、抛毛线球和睡觉</text>
<path d="M40 80h960M40 341h960" stroke="#45465a"/>
"##,
    );
    let captions = [
        ("鼠标靠近", "眼睛先动，脑袋跟着转"),
        ("单击猫身", "眯眼回应，睡着时会醒来"),
        ("来回抚摸", "开启音效后能听见呼噜"),
        ("按住拖动", "松手落地，甩动可以抛起"),
        ("双击猫身", "原地跳起来"),
        ("打个滚", "翻一圈，再坐好"),
        ("抛毛线球", "拖动球再松手，右键收起"),
        ("睡一会儿", "单击猫身叫醒它"),
    ];
    for (i, (title, hint)) in captions.iter().enumerate() {
        let x = 55 + 250 * (i % 4);
        let y = 93 + 264 * (i / 4);
        writeln!(svg, r##"<g transform="translate({x} {y})" text-anchor="middle"><ellipse cx="90" cy="156" rx="65" ry="6" fill="#10101c"/>"##).unwrap();
        match i {
            0 => {
                draw(&mut svg, pose(Action::Sit, 0.5, [1., -0.7]), -9., 0., 1.);
                svg.push_str(r##"<path d="M145 29l4 28 7-7 7 12 6-3-7-12 10-2Z" fill="#ffcb68" stroke="#202130" stroke-width="2.5"/>"##);
            }
            1 => draw(&mut svg, pose(Action::Meow, 0.28, [0.; 2]), -10., 0., 1.),
            2 => {
                draw(
                    &mut svg,
                    pose(Action::Purr, 0.42, [-0.5, -0.1]),
                    -8.,
                    0.,
                    1.,
                );
                draw(&mut svg, Frame::heart(), 114., 0., 0.18);
            }
            3 => draw(&mut svg, Frame::sample(0.6, true, true), -5., -24., 1.),
            4 => {
                draw(&mut svg, pose(Action::Air, 0.28, [0.2, -1.]), -6., -28., 1.);
                svg.push_str(r##"<path d="M26 115v13m-8-21v9m125 6v13" stroke="#ffcb68" stroke-width="3" stroke-linecap="round"/>"##);
            }
            5 => draw(&mut svg, pose(Action::Roll, 0.49, [0.; 2]), 0., 0., 1.),
            6 => {
                draw(&mut svg, pose(Action::Bat, 0.22, [1., 0.8]), -13., 0., 1.);
                draw(&mut svg, Frame::yarn(0.4), 135., 119., 34. / SIDE);
            }
            _ => {
                draw(&mut svg, pose(Action::Sleep, 4., [0.; 2]), -4., 0., 1.);
                draw(&mut svg, Frame::dream(), 98., 19., 37. / SIDE);
            }
        }
        writeln!(
            svg,
            r##"<text x="90" y="195" font-size="21" font-weight="bold" fill="#ffcb68">{title}</text>
<text x="90" y="224" font-size="16" fill="#cdcde1">{hint}</text></g>"##
        )
        .unwrap();
    }
    svg.push_str("</g></svg>\n");
    std::fs::write(output, svg)
}
