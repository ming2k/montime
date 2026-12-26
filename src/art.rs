use optics_app::{
    Ui,
    ui::{Color, IconId, IconPath as Path, Theme, VectorIcon as Icon},
};

pub fn paper() -> Color {
    Color::rgb(249, 248, 242)
}
pub fn ink() -> Color {
    Color::rgb(39, 61, 54)
}
pub fn muted() -> Color {
    Color::rgb(94, 111, 101)
}
pub fn accent() -> Color {
    Color::rgb(48, 91, 75)
}

pub struct Art {
    pub landscape: IconId,
    pub settings: IconId,
    pub reset: IconId,
    pub skip: IconId,
    pub sound: [IconId; 2],
}
impl Art {
    pub fn register(ui: &mut Ui) -> Option<Self> {
        ui.set_theme(
            Theme::light()
                .with_bg(paper())
                .with_fg(ink())
                .with_accent(accent())
                .with_surface_sunken(Color::rgb(232, 236, 227))
                .with_hover(Color::rgb(228, 234, 224))
                .with_border(Color::rgb(204, 213, 202))
                .with_corner_radius(22.)
                .with_font_size(16.)
                .with_icon_size(25.),
        );

        let mut register = |icon: Icon| ui.register_icon(&icon);
        let scene = Icon::new()
            .fill_colored(Path::new().circle(12., 12., 12.), Color::rgb(239, 234, 218))
            .fill_colored(
                Path::new().circle(14.7, 7.8, 2.35),
                Color::rgb(214, 115, 81),
            )
            .fill_colored(
                Path::new()
                    .move_to(0., 12.)
                    .cubic_to(3., 11.8, 5., 8., 7., 8.5)
                    .cubic_to(10., 9., 11., 12.5, 15., 11.)
                    .cubic_to(19., 9., 21., 10., 24., 12.)
                    .cubic_to(24., 18.63, 18.63, 24., 12., 24.)
                    .cubic_to(5.37, 24., 0., 18.63, 0., 12.)
                    .close(),
                Color::rgb(202, 211, 193),
            )
            .fill_colored(
                Path::new()
                    .move_to(0.38, 15.)
                    .cubic_to(6., 16., 10., 13., 13., 13.)
                    .cubic_to(18., 13., 20., 9.7, 23.9, 10.5)
                    .cubic_to(24.85, 17.8, 19., 24., 12., 24.)
                    .cubic_to(6.4, 24., 1.7, 20.2, 0.38, 15.)
                    .close(),
                Color::rgb(147, 170, 153),
            )
            .fill_colored(
                Path::new()
                    .move_to(0., 12.)
                    .cubic_to(4., 11., 7., 15., 11., 15.5)
                    .cubic_to(15., 16., 16., 17.5, 21., 19.94)
                    .cubic_to(18.8, 22.5, 15.6, 24., 12., 24.)
                    .cubic_to(5.37, 24., 0., 18.63, 0., 12.)
                    .close(),
                Color::rgb(85, 122, 107),
            )
            .fill_colored(
                Path::new()
                    .move_to(4.06, 21.)
                    .cubic_to(9., 20.5, 10., 18.6, 14., 17.6)
                    .cubic_to(19., 16.4, 20., 14., 23.82, 14.)
                    .cubic_to(22.8, 19.9, 17.9, 24., 12., 24.)
                    .quad_to(7.4, 24., 4.06, 21.)
                    .close(),
                accent(),
            );
        let speaker = Path::new()
            .move_to(3., 9.)
            .line_to(7., 9.)
            .line_to(12., 5.)
            .line_to(12., 19.)
            .line_to(7., 15.)
            .line_to(3., 15.)
            .close();
        Some(Self {
            landscape: register(scene)?,
            settings: register(
                Icon::new().stroke(
                    Path::new()
                        .move_to(3., 7.)
                        .line_to(8., 7.)
                        .circle(10.5, 7., 2.5)
                        .move_to(13., 7.)
                        .line_to(21., 7.)
                        .move_to(3., 17.)
                        .line_to(12., 17.)
                        .circle(14.5, 17., 2.5)
                        .move_to(17., 17.)
                        .line_to(21., 17.),
                ),
            )?,
            reset: register(
                Icon::new().stroke(
                    Path::new()
                        .move_to(4., 4.)
                        .line_to(4., 10.)
                        .line_to(10., 10.)
                        .move_to(4., 10.)
                        .cubic_to(6., 1., 20., 2., 20., 12.)
                        .cubic_to(20., 21., 8., 23., 4.5, 15.),
                ),
            )?,
            skip: register(
                Icon::new().stroke(
                    Path::new()
                        .move_to(5., 5.)
                        .line_to(15., 12.)
                        .line_to(5., 19.)
                        .close()
                        .move_to(19., 5.)
                        .line_to(19., 19.),
                ),
            )?,
            sound: [
                register(
                    Icon::new().stroke(
                        speaker
                            .clone()
                            .move_to(16., 10.)
                            .line_to(21., 15.)
                            .move_to(16., 15.)
                            .line_to(21., 10.),
                    ),
                )?,
                register(
                    Icon::new().stroke(
                        speaker
                            .move_to(15., 9.)
                            .quad_to(18., 12., 15., 15.)
                            .move_to(18., 6.)
                            .quad_to(24., 12., 18., 18.),
                    ),
                )?,
            ],
        })
    }
}
