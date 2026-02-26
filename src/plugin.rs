use crate::commands::CommandRegistry;

pub trait Plugin: Send + Sync {
    fn name(&self) -> &str;
    fn register(&self, commands: &mut CommandRegistry);
}

#[derive(Default)]
pub struct PluginManager {
    plugins: Vec<Box<dyn Plugin>>,
}

impl PluginManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_plugin<P>(&mut self, plugin: P)
    where
        P: Plugin + 'static,
    {
        self.plugins.push(Box::new(plugin));
    }

    pub fn register_all(&self, commands: &mut CommandRegistry) {
        for plugin in &self.plugins {
            plugin.register(commands);
        }
    }

    pub fn plugin_names(&self) -> Vec<&str> {
        self.plugins.iter().map(|p| p.name()).collect()
    }
}
