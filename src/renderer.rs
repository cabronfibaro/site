use gray_matter::Matter;
use gray_matter::engine::YAML;
use serde::{Deserialize, Serialize};

use std::{collections::HashMap, error::Error, fs, io, path::Path};
use tera::{Context, Tera};

use crate::{init_folder, parse_markdown};

#[allow(dead_code)]
#[derive(Serialize, Deserialize, Debug)]
pub struct Post {
    pub title: String,
    pub description: String,
    pub pub_date: String,

    #[serde(default)]
    pub url: String,
}

pub struct SiteData {
    pub posts: Vec<Post>,
}

pub trait Renderer {
    fn render(
        &self,
        tera: &Tera,
        content: (String, Option<String>),
        site_data: &SiteData,
    ) -> Result<String, Box<dyn std::error::Error>>;
}

pub struct IndexRenderer;

impl Renderer for IndexRenderer {
    fn render(
        &self,
        tera: &Tera,
        content: (String, Option<String>),
        site_data: &SiteData,
    ) -> Result<String, Box<dyn std::error::Error>> {
        let (body, _) = content;
        let mut context = Context::new();

        context.insert("content", &body);
        context.insert("heading", &"");
        context.insert("description", &"");
        context.insert("posts", &site_data.posts);

        Ok(tera.render("index.html", &context)?)
    }
}

pub struct PostRenderer;

impl Renderer for PostRenderer {
    fn render(
        &self,
        tera: &Tera,
        content: (String, Option<String>),
        #[allow(unused_variables)] site_data: &SiteData,
    ) -> Result<String, Box<dyn std::error::Error>> {
        let (body, frontmatter) = content;
        let mut context = Context::new();

        if let Some(fm) = frontmatter {
            let matter = Matter::<YAML>::new();
            let parsed = matter.parse::<Post>(&fm).map_err(io::Error::other)?;

            if let Some(data) = parsed.data {
                context.insert("title", &data.title);
                context.insert("description", &data.description);
                context.insert("date", &data.pub_date);
                context.insert("url", &data.url);
            }
        }

        context.insert("content", &body);
        Ok(tera.render("article.html", &context)?)
    }
}

pub fn render_pages(
    tera: &Tera,
    paths: &HashMap<String, Vec<String>>,
    site_data: &mut SiteData,
) -> Result<(), Box<dyn Error>> {
    for (folder, files) in paths {
        if folder != "index" {
            init_folder(folder)?;
        }

        for file in files {
            let content = parse_markdown(file)?;

            let renderer: Box<dyn Renderer> = match folder.as_str() {
                "posts" => {
                    let (_, frontmatter) = parse_markdown(file)?;

                    if let Some(fm) = frontmatter {
                        let matter = Matter::<YAML>::new();
                        let parsed = matter.parse::<Post>(&fm).map_err(io::Error::other)?;

                        if let Some(mut data) = parsed.data {
                            let filename = Path::new(file).file_stem().unwrap().to_string_lossy();
                            data.url = format!("/{}/{}.html", folder, filename);
                            site_data.posts.push(data);
                        }
                    }

                    Box::new(PostRenderer)
                }
                _ => continue,
            };

            let filename = Path::new(file).file_stem().unwrap().to_string_lossy();

            let html = renderer.render(tera, content, site_data)?;
            let dst = Path::new("dist")
                .join(if folder == "index" {
                    Path::new("")
                } else {
                    Path::new(&folder)
                })
                .join(format!("{}.html", filename));

            fs::write(dst, html)?;
        }
    }

    Ok(())
}

pub fn render_index(tera: &Tera, file: &str, site_data: &SiteData) -> Result<(), Box<dyn Error>> {
    let content = parse_markdown(file)?;
    let renderer = IndexRenderer;
    let html = renderer.render(tera, content, site_data)?;
    let filename = Path::new(file).file_stem().unwrap().to_string_lossy();
    let dst = Path::new("dist").join(format!("{}.html", filename));
    fs::write(dst, html)?;
    Ok(())
}
