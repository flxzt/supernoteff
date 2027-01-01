// Imports
use crate::{Context, Parse, SnParseErr, SnParseErrKind};
use base64::prelude::*;
use core::fmt::Debug;
use std::collections::HashMap;

/// Represents a Supernote '.note' note
#[derive(Debug)]
pub struct Note<'input> {
    /// The marker section
    pub marker: Marker<'input>,
    /// The header section
    pub header: Header<'input>,
    /// The footer section
    pub footer: Footer<'input>,
    /// Note backgrounds
    pub backgrounds: HashMap<&'input str, Background<'input>>,
    /// Note pages
    pub pages: Vec<Page<'input>>,
}

impl<'input> Note<'input> {
    /// Parse a Supernote '.note' note.
    pub fn parse(bytes: &'input [u8]) -> Result<Self, SnParseErr<'input>> {
        if bytes.is_empty() {
            return Err(SnParseErr::oob(0));
        }

        let mut ctx = Context::new(bytes);
        let marker = Marker::parse(&mut ctx)?;
        let header = Header::parse(&mut ctx)?;
        let footer = Footer::parse(&mut ctx)?;

        let mut pages = Vec::new();
        let mut i = 1;
        while let Some(page_start) = footer.values.get(format!("PAGE{i}").as_str()) {
            ctx.set_pos(
                page_start
                    .parse::<usize>()
                    .map_err(|src| SnParseErr::from_kind(ctx.pos(), src))?,
            )?;
            pages.push(Page::parse(&mut ctx)?);
            i += 1;
        }

        let mut backgrounds = HashMap::new();
        for (name, bg_start) in footer
            .values
            .iter()
            .filter_map(|(key, val)| key.strip_prefix("STYLE_").map(|key| (key, val)))
        {
            ctx.set_pos(
                bg_start
                    .parse::<usize>()
                    .map_err(|src| SnParseErr::from_kind(ctx.pos(), src))?,
            )?;
            backgrounds.insert(name, Background::parse(&mut ctx)?);
        }

        let note = Self {
            marker,
            header,
            footer,
            pages,
            backgrounds,
        };
        Ok(note)
    }
}

/// Marker section
#[derive(Debug)]
pub struct Marker<'input> {
    /// Note magic str
    pub magic: &'input str,
    /// Note tag
    pub tag: &'input str,
    /// Note version
    pub version: &'input str,
}

impl<'input> Parse<'input> for Marker<'input> {
    fn parse(ctx: &mut Context<'input>) -> Result<Self, SnParseErr<'input>> {
        let pos = ctx.pos();
        let magic = ctx.parse_str(0x04)?;
        if magic != "note" {
            return Err(SnParseErr::from_kind(
                pos,
                SnParseErrKind::UnsupportedMagic(magic),
            ));
        }
        let tag = ctx.parse_str(0x0c)?;
        let pos = ctx.pos();
        let version = ctx.parse_str(0x08)?;
        if !matches!(version, "20230015" | "20260016") {
            return Err(SnParseErr::from_kind(
                pos,
                SnParseErrKind::UnsupportedNoteVersion(version),
            ));
        }
        let marker = Self {
            magic,
            tag,
            version,
        };
        Ok(marker)
    }
}

/// Header section
#[derive(Debug)]
pub struct Header<'input> {
    /// Header key-value pairs
    pub values: HashMap<&'input str, &'input str>,
}

impl<'input> Parse<'input> for Header<'input> {
    fn parse(ctx: &mut Context<'input>) -> Result<Self, SnParseErr<'input>> {
        let size = u32::parse(ctx)?;
        let start = ctx.pos();
        let end = start
            .checked_add(size as usize)
            .ok_or(SnParseErr::oob(start))?;
        if end > ctx.bytes_len() {
            return Err(SnParseErr::oob(start));
        }
        let mut values = HashMap::new();
        while ctx.pos() < end {
            let (key, val) = ctx.parse_key_value()?;
            values.insert(key, val);
        }
        let header = Self { values };
        Ok(header)
    }
}

/// Footer section
#[derive(Debug)]
pub struct Footer<'input> {
    /// Footer key-value pairs
    pub values: HashMap<&'input str, &'input str>,
}

impl<'input> Parse<'input> for Footer<'input> {
    fn parse(ctx: &mut Context<'input>) -> Result<Self, SnParseErr<'input>> {
        let end = ctx.bytes_len();
        ctx.set_pos(end.checked_sub(0x04).ok_or(SnParseErr::oob(ctx.pos()))?)?;
        let next = u32::parse(ctx)? as usize;
        ctx.set_pos(next)?;
        let size = u32::parse(ctx)?;
        let start = ctx.pos();
        let end = start
            .checked_add(size as usize)
            .ok_or(SnParseErr::oob(start))?;
        if end > ctx.bytes_len() {
            return Err(SnParseErr::oob(start));
        }
        let mut values = HashMap::new();
        while ctx.pos() < end {
            let (key, val) = ctx.parse_key_value()?;
            values.insert(key, val);
        }
        let footer = Self { values };
        Ok(footer)
    }
}

/// Note page
#[derive(Debug)]
pub struct Page<'input> {
    /// Page key-value pairs
    pub values: HashMap<&'input str, &'input str>,
    /// Page style, matching the name of one background stored in [Note]
    pub style: String,
    /// Background layer
    pub bglayer: Layer<'input>,
    /// Main layer
    pub mainlayer: Layer<'input>,
    /// User Layer 1, optional
    pub layer1: Option<Layer<'input>>,
    /// User Layer 2, optional
    pub layer2: Option<Layer<'input>>,
    /// User Layer 3, optional
    pub layer3: Option<Layer<'input>>,
    /// Page path (ink) data
    pub totalpath: Option<TotalPath<'input>>,
}

impl<'input> Parse<'input> for Page<'input> {
    fn parse(ctx: &mut Context<'input>) -> Result<Self, SnParseErr<'input>> {
        let size = u32::parse(ctx)?;
        let start = ctx.pos();
        let end = start
            .checked_add(size as usize)
            .ok_or(SnParseErr::oob(start))?;
        if end > ctx.bytes_len() {
            return Err(SnParseErr::oob(start));
        }
        let mut values = HashMap::new();
        while ctx.pos() < end {
            let (key, val) = ctx.parse_key_value()?;
            values.insert(key, val);
        }

        let style = *values.get("PAGESTYLE").ok_or(SnParseErr::from_kind(
            ctx.pos(),
            SnParseErrKind::KeyValueError("Value 'PAGESTYLE' not found".to_string()),
        ))?;
        let style = if let Some(md5) = values.get("PAGESTYLEMD5").copied() {
            format!("{style}{md5}")
        } else {
            style.to_string()
        };

        let pos_bglayer = values
            .get("BGLAYER")
            .ok_or(SnParseErr::from_kind(
                ctx.pos(),
                SnParseErrKind::KeyValueError("Value 'BGLAYER' not found.".to_string()),
            ))?
            .parse::<usize>()
            .map_err(|src| SnParseErr::from_kind(ctx.pos(), src))?;
        ctx.set_pos(pos_bglayer)?;
        let bglayer = Layer::parse(ctx)?;

        let pos_mainlayer = values
            .get("MAINLAYER")
            .ok_or(SnParseErr::from_kind(
                ctx.pos(),
                SnParseErrKind::KeyValueError("Value 'MAINLAYER' not found.".to_string()),
            ))?
            .parse::<usize>()
            .map_err(|src| SnParseErr::from_kind(ctx.pos(), src))?;
        ctx.set_pos(pos_mainlayer)?;
        let mainlayer = Layer::parse(ctx)?;

        let mut layers: [Option<Layer>; 3] = Default::default();
        for (i, layer) in (1..).zip(layers.iter_mut()) {
            let pos = values
                .get(format!("LAYER{i}").as_str())
                .ok_or(SnParseErr::from_kind(
                    ctx.pos(),
                    SnParseErrKind::KeyValueError(format!("Value 'LAYER{i}' not found.")),
                ))?
                .parse::<usize>()
                .map_err(|src| SnParseErr::from_kind(ctx.pos(), src))?;
            if pos > 0 {
                ctx.set_pos(pos)?;
                *layer = Some(Layer::parse(ctx)?);
            }
        }

        let totalpath_addr = values
            .get("TOTALPATH")
            .ok_or(SnParseErr::from_kind(
                ctx.pos(),
                SnParseErrKind::KeyValueError("Value 'TOTALPATH' not found.".to_string()),
            ))?
            .parse::<usize>()
            .map_err(|src| SnParseErr::from_kind(ctx.pos(), src))?;
        let totalpath = if totalpath_addr == 0 {
            None
        } else {
            ctx.set_pos(totalpath_addr)?;
            Some(TotalPath::parse(ctx)?)
        };

        let page = Page {
            values,
            bglayer,
            mainlayer,
            layer1: layers[0].take(),
            layer2: layers[1].take(),
            layer3: layers[2].take(),
            totalpath,
            style,
        };
        Ok(page)
    }
}

/// Page layer
#[derive(Debug)]
pub struct Layer<'input> {
    /// Layer key-value pairs
    pub values: HashMap<&'input str, &'input str>,
}

impl<'input> Parse<'input> for Layer<'input> {
    fn parse(ctx: &mut Context<'input>) -> Result<Self, SnParseErr<'input>> {
        let size = u32::parse(ctx)?;
        let start = ctx.pos();
        let end = start
            .checked_add(size as usize)
            .ok_or(SnParseErr::oob(start))?;
        if end > ctx.bytes_len() {
            return Err(SnParseErr::oob(start));
        }
        let mut values = HashMap::new();
        while ctx.pos() < end {
            let (key, val) = ctx.parse_key_value()?;
            values.insert(key, val);
        }
        let layer = Layer { values };
        Ok(layer)
    }
}

/// Path (ink) data
#[derive(Debug)]
pub struct TotalPath<'input> {
    /// Trails (ink)
    pub trails: Vec<Trail<'input>>,
}

impl<'input> Parse<'input> for TotalPath<'input> {
    fn parse(ctx: &mut Context<'input>) -> Result<Self, SnParseErr<'input>> {
        let trails_size = u32::parse(ctx)?;
        let trails_end = ctx
            .pos()
            .checked_add(trails_size as usize)
            .ok_or(SnParseErr::oob(ctx.pos()))?;
        if trails_end > ctx.bytes_len() {
            return Err(SnParseErr::oob(ctx.pos()));
        }
        let len = u32::parse(ctx)?;
        let mut trails = Vec::new();
        for _ in 0..len {
            let size = u32::parse(ctx)?;
            let start = ctx.pos();
            let end = start
                .checked_add(size as usize)
                .ok_or(SnParseErr::oob(start))?;
            if end > ctx.bytes_len() || end > trails_end {
                return Err(SnParseErr::oob(start));
            }
            let trail = Trail::parse(ctx)?;
            ctx.set_pos(end)?;
            trails.push(trail);
        }
        let totalpath = Self { trails };
        Ok(totalpath)
    }
}

/// A single trail (ink)
#[allow(missing_docs)]
pub struct Trail<'input> {
    pub pen: Pen,
    pub color: Color,
    pub m_thickness: u32,
    pub rec_mod: u32,
    pub font_width: u32,
    pub font_height: u32,
    pub flag_pen_up: i32,
    pub page_num: u32,
    pub trail_num: u32,
    pub flag_special: u32,
    pub pre_num: i32,
    pub layer: u32,
    pub predict_name: PredictName<'input>,
    pub up_left_point: PointI32,
    pub key_point: PointI32,
    pub down_right_point: PointI32,
    pub wacom_emr_type: i32,
    pub screen_height: u32,
    pub screen_width: u32,
    pub write_app_name: &'input str,
    pub m_emr_point_axis: u32,
    pub m_mupdf_chapter: u32,
    pub m_mupdf_position: u32,
    pub m_mupdf_offset_x: u32,
    pub m_mupdf_offset_y: u32,
    pub disable_area_list: Vec<[u32; 6]>,
    pub m_points: Vec<PointI32>,
    pub pressures: Vec<Pressure>,
    pub angles: Vec<Angle>,
    pub flag_draw: Vec<u8>,
    pub epa_points: Vec<PointI32>,
    pub epa_grays: Vec<i32>,
    // Seems to be related to whether stroke should be shown or not.
    // Seen values:
    // - 0x00000000 should be shown
    // - 0xFFFFFFFB and 0xFFFFFF9D "old" strokes that were moved or deleted
    pub m_trail_status: i32,
    pub m_copy: u32,
    pub m_trail_num_in_page: u32,
    pub m_before_shift_angle: u32,
    pub m_after_shift_angle: u32,
    pub m_before_shift_rect: [u32; 4],
    pub m_after_shift_rect: [u32; 4],
    pub m_control_nums: Vec<i32>,
    pub m_group_num: u32,
    pub m_group_nest: u32,
    pub m_group_end: u8,
    pub m_render_flag: u8,
    pub m_contours: Vec<Vec<PointF32>>,
    pub m_hierarchy: Vec<[u32; 4]>,
    pub m_trail_father: i32,
    pub m_factor_resize: f64,
    pub m_filter_flag: u8,
    pub m_rotate_angle: i32,
    pub m_erase_line_trail_num: Vec<i32>,
    pub m_redraw_width: u32,
    pub m_redraw_height: u32,
    pub m_trail_type: u32,
    pub m_recogn_flag: u8,
    pub m_link_info: Vec<String>,
    pub m_link_image_string: &'input str,
    pub m_custom_string: &'input str,
    pub m_draw_version: u32,
    pub mark_pen_d_fill_dir: Vec<PointF32>,
    // In older version 20230015 these trailing fields are not present, so ignore for now.
    //pub m_user_data: &'input str,
    //pub m_flag_draw_user_cont: u8,
}

impl<'input> Debug for Trail<'input> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Trail")
            .field("pen", &self.pen)
            .field("color", &self.color)
            .field("m_thickness", &self.m_thickness)
            .field("rec_mod", &self.rec_mod)
            .field("font_width", &self.font_width)
            .field("font_height", &self.font_height)
            .field("flag_pen_up", &self.flag_pen_up)
            .field("page_num", &self.page_num)
            .field("trail_num", &self.trail_num)
            .field("flag_special", &self.flag_special)
            .field("pre_num", &self.pre_num)
            .field("layer", &self.layer)
            .field("predict_name", &self.predict_name)
            .field("up_left_point", &self.up_left_point)
            .field("key_point", &self.key_point)
            .field("down_right_point", &self.down_right_point)
            .field("wacom_emr_type", &self.wacom_emr_type)
            .field("screen_height", &self.screen_height)
            .field("screen_width", &self.screen_width)
            .field("write_app_name", &self.write_app_name)
            .field("m_emr_point_axis", &self.m_emr_point_axis)
            .field("m_mupdf_chapter", &self.m_mupdf_chapter)
            .field("m_mupdf_position", &self.m_mupdf_position)
            .field("m_mupdf_offset_x", &self.m_mupdf_offset_x)
            .field("m_mupdf_offset_y", &self.m_mupdf_offset_y)
            .field(
                "disable_area_list",
                &format_args!("[..;{}]", self.disable_area_list.len()),
            )
            .field("m_points", &format_args!("[..;{}]", self.m_points.len()))
            .field("pressures", &format_args!("[..;{}]", self.pressures.len()))
            .field("angles", &format_args!("[..;{}]", self.angles.len()))
            .field("flag_draw", &format_args!("[..;{}]", self.flag_draw.len()))
            .field(
                "epa_points",
                &format_args!("[..;{}]", self.epa_points.len()),
            )
            .field("epa_grays", &format_args!("[..;{}]", self.epa_grays.len()))
            .field("m_trail_status", &self.m_trail_status)
            .field("m_copy", &self.m_copy)
            .field("m_trail_num_in_page", &self.m_trail_num_in_page)
            .field("m_before_shift_angle", &self.m_before_shift_angle)
            .field("m_after_shift_angle", &self.m_after_shift_angle)
            .field("m_before_shift_rect", &self.m_before_shift_rect)
            .field("m_after_shift_rect", &self.m_after_shift_rect)
            .field(
                "m_control_nums",
                &format_args!("[..;{}]", self.m_control_nums.len()),
            )
            .field("m_group_num", &self.m_group_num)
            .field("m_group_nest", &self.m_group_nest)
            .field("m_group_end", &self.m_group_end)
            .field("m_render_flag", &self.m_render_flag)
            .field(
                "m_contours",
                &format_args!("[..;{}]", self.m_contours.len()),
            )
            .field(
                "m_hierarchy",
                &format_args!("[..;{}]", self.m_hierarchy.len()),
            )
            .field("m_trail_father", &self.m_trail_father)
            .field("m_factor_resize", &self.m_factor_resize)
            .field("m_filter_flag", &self.m_filter_flag)
            .field("m_rotate_angle", &self.m_rotate_angle)
            .field(
                "m_erase_line_trail_num",
                &format_args!("[..;{}]", self.m_erase_line_trail_num.len()),
            )
            .field("m_redraw_width", &self.m_redraw_width)
            .field("m_redraw_height", &self.m_redraw_height)
            .field("m_trail_type", &self.m_trail_type)
            .field("m_recogn_flag", &self.m_recogn_flag)
            .field("m_link_info", &self.m_link_info)
            .field("m_link_image_string", &self.m_link_image_string)
            .field("m_custom_string", &self.m_custom_string)
            .field("m_draw_version", &self.m_draw_version)
            .field(
                "mark_pen_d_fill_dir",
                &format_args!("[..;{}]", self.mark_pen_d_fill_dir.len()),
            )
            .finish()
    }
}

impl<'input> Parse<'input> for Trail<'input> {
    fn parse(ctx: &mut Context<'input>) -> Result<Self, SnParseErr<'input>> {
        let pen = Pen::parse(ctx)?;
        let color = Color::parse(ctx)?;
        let m_thickness = u32::parse(ctx)?;
        let rec_mod = u32::parse(ctx)?;
        let font_width = u32::parse(ctx)?;
        let font_height = u32::parse(ctx)?;
        let flag_pen_up = i32::parse(ctx)?;
        let page_num = u32::parse(ctx)?;
        let trail_num = u32::parse(ctx)?;
        let flag_special = u32::parse(ctx)?;
        let pre_num = i32::parse(ctx)?;
        let layer = u32::parse(ctx)?;
        let predict_name = PredictName::parse(ctx)?;
        let up_left_point = PointI32::parse(ctx)?;
        let key_point = PointI32::parse(ctx)?;
        let down_right_point = PointI32::parse(ctx)?;
        let wacom_emr_type = i32::parse(ctx)?;
        let screen_height = u32::parse(ctx)?;
        let screen_width = u32::parse(ctx)?;
        let write_app_name = ctx.parse_str(52)?;
        let m_emr_point_axis = u32::parse(ctx)?;
        let m_mupdf_chapter = u32::parse(ctx)?;
        let m_mupdf_position = u32::parse(ctx)?;
        let m_mupdf_offset_x = u32::parse(ctx)?;
        let m_mupdf_offset_y = u32::parse(ctx)?;
        let disable_area_list: Vec<[u32; 6]> = SizedArray::parse(ctx)?.into_vec();
        let points: Vec<PointI32> = SizedArray::parse(ctx)?.into_vec();
        let pressures: Vec<Pressure> = SizedArray::parse(ctx)?.into_vec();
        let tilts: Vec<Angle> = SizedArray::parse(ctx)?.into_vec();
        let flag_draw: Vec<u8> = SizedArray::parse(ctx)?.into_vec();
        let epa_points: Vec<PointI32> = SizedArray::parse(ctx)?.into_vec();
        let epa_grays: Vec<i32> = SizedArray::parse(ctx)?.into_vec();
        let m_trail_status = i32::parse(ctx)?;
        let m_copy = u32::parse(ctx)?;
        let m_trail_num_in_page = u32::parse(ctx)?;
        let m_before_shift_angle = u32::parse(ctx)?;
        let m_after_shift_angle = u32::parse(ctx)?;
        let m_before_shift_rect = <[u32; 4]>::parse(ctx)?;
        let m_after_shift_rect = <[u32; 4]>::parse(ctx)?;
        let m_control_nums: Vec<i32> = SizedArray::parse(ctx)?.into_vec();
        let m_group_num = u32::parse(ctx)?;
        let m_group_nest = u32::parse(ctx)?;
        let m_group_end = u8::parse(ctx)?;
        let m_render_flag = u8::parse(ctx)?;

        let point_contour_len = u32::parse(ctx)?;
        let mut m_contours: Vec<Vec<PointF32>> = Vec::new();
        for _ in 0..point_contour_len {
            m_contours.push(SizedArray::parse(ctx)?.into_vec());
        }

        let m_hierarchy: Vec<[u32; 4]> = SizedArray::parse(ctx)?.into_vec();
        let m_trail_father = i32::parse(ctx)?;
        let m_factor_resize = f64::parse(ctx)?;
        let m_filter_flag = u8::parse(ctx)?;
        let m_rotate_angle = i32::parse(ctx)?;
        let m_erase_line_trail_num: Vec<i32> = SizedArray::parse(ctx)?.into_vec();
        let m_redraw_width = u32::parse(ctx)?;
        let m_redraw_height = u32::parse(ctx)?;
        let m_trail_type = u32::parse(ctx)?;
        let m_recogn_flag = u8::parse(ctx)?;
        let m_link_info = LinkInfo::parse(ctx)?.into_vec();
        let m_link_image_string = SizedStr::parse(ctx)?.into_str();
        let m_custom_string = SizedStr::parse(ctx)?.into_str();
        let m_draw_version = u32::parse(ctx)?;
        let mark_pen_d_fill_dir: Vec<PointF32> = SizedArray::parse(ctx)?.into_vec();

        let stroke = Self {
            pen,
            color,
            m_thickness,
            rec_mod,
            font_width,
            font_height,
            flag_pen_up,
            page_num,
            trail_num,
            flag_special,
            pre_num,
            layer,
            predict_name,
            up_left_point,
            key_point,
            down_right_point,
            wacom_emr_type,
            screen_height,
            screen_width,
            write_app_name,
            m_emr_point_axis,
            m_mupdf_chapter,
            m_mupdf_position,
            m_mupdf_offset_x,
            m_mupdf_offset_y,
            disable_area_list,
            m_points: points,
            pressures,
            angles: tilts,
            flag_draw,
            epa_points,
            epa_grays,
            m_trail_status,
            m_copy,
            m_trail_num_in_page,
            m_before_shift_angle,
            m_after_shift_angle,
            m_before_shift_rect,
            m_after_shift_rect,
            m_control_nums,
            m_group_num,
            m_group_nest,
            m_group_end,
            m_render_flag,
            m_contours,
            m_hierarchy,
            m_trail_father,
            m_factor_resize,
            m_filter_flag,
            m_rotate_angle,
            m_erase_line_trail_num,
            m_redraw_width,
            m_redraw_height,
            m_trail_type,
            m_recogn_flag,
            m_link_info,
            m_link_image_string,
            m_custom_string,
            m_draw_version,
            mark_pen_d_fill_dir,
        };
        Ok(stroke)
    }
}

#[derive(Debug)]
pub(crate) struct SizedArray<T>(pub Vec<T>);

impl<'input, T> Parse<'input> for SizedArray<T>
where
    T: Parse<'input>,
{
    fn parse(ctx: &mut Context<'input>) -> Result<Self, SnParseErr<'input>> {
        let len = u32::parse(ctx)?;
        let mut array = Vec::new();
        for _ in 0..len {
            array.push(T::parse(ctx)?);
        }
        Ok(Self(array))
    }
}

impl<T: for<'input> Parse<'input>> SizedArray<T> {
    fn into_vec(self) -> Vec<T> {
        self.0
    }
}

#[derive(Debug)]
pub(crate) struct SizedStr<'input>(&'input str);

impl<'input> Parse<'input> for SizedStr<'input> {
    fn parse(ctx: &mut Context<'input>) -> Result<Self, SnParseErr<'input>> {
        let size = u32::parse(ctx)?;
        let str = ctx.parse_str(size as usize)?;
        Ok(Self(str))
    }
}

impl<'input> SizedStr<'input> {
    fn into_str(self) -> &'input str {
        self.0
    }
}

#[derive(Debug)]
pub(crate) struct LinkInfo(Vec<String>);

impl<'input> Parse<'input> for LinkInfo {
    fn parse(ctx: &mut Context<'input>) -> Result<Self, SnParseErr<'input>> {
        let size = u32::parse(ctx)?;
        let start = ctx.pos();
        let str = ctx.parse_str(size as usize)?;
        if str == "none" {
            return Ok(Self(vec!["none".to_string()]));
        }
        let mut vals = Vec::new();

        for seg in str.split(',').filter(|seg| !seg.is_empty()) {
            let decoded = BASE64_STANDARD
                .decode(seg)
                .map_err(|src| SnParseErr::from_kind(ctx.pos(), src))?;
            let val_str = String::from_utf8(decoded)
                .map_err(|src| SnParseErr::from_kind(start, src.utf8_error()))?;
            vals.push(val_str);
        }
        Ok(Self(vals))
    }
}

impl LinkInfo {
    fn into_vec(self) -> Vec<String> {
        self.0
    }
}

/// A point with x,y values as integer numbers
#[derive(Debug)]
pub struct PointI32 {
    /// Value on the X-axis
    pub x: i32,
    /// Value on the Y-axis
    pub y: i32,
}

impl<'input> Parse<'input> for PointI32 {
    fn parse(ctx: &mut Context<'input>) -> Result<Self, SnParseErr<'input>> {
        // This is intentionally inverted, y comes before x in the file.
        let y = i32::parse(ctx)?;
        let x = i32::parse(ctx)?;
        Ok(Self { x, y })
    }
}

/// A point with x,y values as floating-point numbers
#[derive(Debug)]
pub struct PointF32 {
    /// Value on the X-axis
    pub x: f32,
    /// Value on the Y-axis
    pub y: f32,
}

impl<'input> Parse<'input> for PointF32 {
    fn parse(ctx: &mut Context<'input>) -> Result<Self, SnParseErr<'input>> {
        Ok(Self {
            x: f32::parse(ctx)?,
            y: f32::parse(ctx)?,
        })
    }
}

/// Pressure value
#[derive(Debug)]
pub struct Pressure(pub u16);

impl<'input> Parse<'input> for Pressure {
    fn parse(ctx: &mut Context<'input>) -> Result<Self, SnParseErr<'input>> {
        Ok(Self(u16::parse(ctx)?))
    }
}

/// Angle values
#[derive(Debug)]
pub struct Angle {
    /// Value on the X-axis
    pub x: i16,
    /// Value on the Y-axis
    pub y: i16,
}

impl<'input> Parse<'input> for Angle {
    fn parse(ctx: &mut Context<'input>) -> Result<Self, SnParseErr<'input>> {
        Ok(Self {
            x: i16::parse(ctx)?,
            y: i16::parse(ctx)?,
        })
    }
}

/// Pen identifier
#[derive(PartialEq, PartialOrd)]
pub enum Pen {
    /// A heading or link box.\
    /// Stroke or fill depending on [Trail] field "predict_name".
    Box,
    /// The special eraser pen
    Eraser,
    /// Lasso selection tool
    Lasso,
    /// Trail recognized as star marker
    Star,
    /// Calligraphy pen
    Calligraphy,
    /// Needle-point pen
    Needlepoint,
    /// Marker pen
    Marker,
    /// Ink pen
    Ink,
    /// Unknown pen
    Unknown(u32),
}

impl Debug for Pen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Box => write!(f, "Box"),
            Self::Eraser => write!(f, "Eraser"),
            Self::Lasso => write!(f, "Lasso"),
            Self::Star => write!(f, "Star"),
            Self::Calligraphy => write!(f, "Calligraphy"),
            Self::Needlepoint => write!(f, "Needlepoint"),
            Self::Marker => write!(f, "Marker"),
            Self::Ink => write!(f, "Ink"),
            Self::Unknown(arg0) => f
                .debug_tuple("Unknown")
                .field(&format!("0x{:x}", *arg0))
                .finish(),
        }
    }
}

impl<'input> Parse<'input> for Pen {
    fn parse(ctx: &mut Context<'input>) -> Result<Self, SnParseErr<'input>> {
        let pen = match u32::parse(ctx)? {
            0x00 => Self::Box,
            0x03 => Self::Eraser,
            0x04 => Self::Lasso,
            0x05 => Self::Star,
            0x0f => Self::Calligraphy,
            0x0a => Self::Needlepoint,
            0x0b => Self::Marker,
            0x10 => Self::Ink,
            u => Self::Unknown(u),
        };
        Ok(pen)
    }
}

/// Color identifier
#[derive(PartialEq, PartialOrd)]
pub enum Color {
    /// Black color
    Black,
    /// Dark grey color
    DarkGrey,
    /// Light grey color
    LightGrey,
    /// White color
    White,
    /// Special eraser color
    EraserColor,
    /// Unknown color
    Unknown(u32),
}

impl Debug for Color {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Black => write!(f, "Black"),
            Self::DarkGrey => write!(f, "DarkGrey"),
            Self::LightGrey => write!(f, "LightGrey"),
            Self::White => write!(f, "White"),
            Self::EraserColor => write!(f, "EraserColor"),
            Self::Unknown(arg0) => f
                .debug_tuple("Unknown")
                .field(&format!("0x{:x}", *arg0))
                .finish(),
        }
    }
}

impl<'input> Parse<'input> for Color {
    fn parse(ctx: &mut Context<'input>) -> Result<Self, SnParseErr<'input>> {
        let color = match u32::parse(ctx)? {
            // 0x01 when marker, 0x00 otherwise
            0x00 | 0x01 => Self::Black,
            // 0x9e when marker, 0x9d otherwise
            0x9d | 0x9e => Self::DarkGrey,
            // 0xca when marker, 0xc9 otherwise
            0xc9 | 0xca => Self::LightGrey,
            0xfe => Self::White,
            0xff => Self::EraserColor,
            u => Self::Unknown(u),
        };
        Ok(color)
    }
}

impl Color {
    /// The brightness value of the color
    pub fn brightness(&self) -> u8 {
        match self {
            Color::Black => 0x00,
            Color::DarkGrey => 0x9d,
            Color::LightGrey => 0xc9,
            Color::White => 0xff,
            Color::EraserColor => 0xff,
            Color::Unknown(u) => *u as u8,
        }
    }
}

#[allow(missing_docs)]
#[derive(Debug, PartialEq, PartialOrd)]
pub enum PredictName<'input> {
    Freehand,
    BoxOutline,
    BoxFill,
    StraightLine,
    Star,
    Unknown(&'input str),
}

impl<'input> Parse<'input> for PredictName<'input> {
    fn parse(ctx: &mut Context<'input>) -> Result<Self, SnParseErr<'input>> {
        let name = match ctx.parse_str(52)? {
            "others" => Self::Freehand,
            "0000" => Self::BoxOutline,
            "0001" => Self::BoxFill,
            "straightLine" => Self::StraightLine,
            "fiveStarsSignal" => Self::Star,
            u => Self::Unknown(u),
        };
        Ok(name)
    }
}

/// Page background
pub enum Background<'input> {
    /// Special run-length encoded background image
    RLE(&'input [u8]),
    /// PNG encoded background image
    PNG(&'input [u8]),
}

impl<'input> Debug for Background<'input> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::RLE(_arg0) => write!(f, "RLE"),
            Self::PNG(_arg0) => write!(f, "PNG"),
        }
    }
}

impl<'input> Parse<'input> for Background<'input> {
    fn parse(ctx: &mut Context<'input>) -> Result<Self, SnParseErr<'input>> {
        const PNG_MAGIC: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        let size = u32::parse(ctx)?;
        let start = ctx.pos();
        let range = start
            ..start
                .checked_add(size as usize)
                .ok_or(SnParseErr::oob(start))?;
        let slice = ctx.get_bytes(range)?;
        ctx.pos_incr(size as usize)?;
        if !(slice.starts_with(&PNG_MAGIC)) {
            return Ok(Self::RLE(slice));
        }
        Ok(Self::PNG(slice))
    }
}
