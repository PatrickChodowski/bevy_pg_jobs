
// Collection of very common task implementations
use bevy::prelude::*;
use bevy_pg_calendar::prelude::Calendar;
use rand::Rng;
use rand::RngExt;

use crate::prelude::{PGTask, Job, JobSchedule, JobPaused};
use pg_jobs_proc_macros::PGTask;


pub struct PGJobsCommonPlugin;

impl Plugin for PGJobsCommonPlugin {
    fn build(&self, app: &mut App) {
        app
        .register_type::<DespawnTask>()
        .register_type::<HideTask>()
        .register_type::<ShowTask>()
        .register_type::<RandomWaitTask>()
        .register_type::<WaitTask>()
        .register_type::<LoopTask>()
        .register_type::<TeleportTask>()
        ;
    }
}


#[derive(Component, Clone, Copy, Debug, Reflect, PGTask)]
#[component(storage = "SparseSet")]
#[reflect(Component)]
pub struct DespawnTask;

#[derive(Component, Clone, Copy, Debug, Reflect, PGTask)]
#[component(storage = "SparseSet")]
#[reflect(Component)]
pub struct HideTask;

#[derive(Component, Clone, Copy, Debug, Reflect, PGTask)]
#[component(storage = "SparseSet")]
#[reflect(Component)]
pub struct ShowTask;

#[derive(Component, Clone, Debug, Reflect, PGTask)]
#[component(storage = "SparseSet")]
#[reflect(Component)]
pub struct WaitTask {
    pub schedule: JobSchedule
}

#[derive(Component, Clone, Copy, Debug, Reflect, PGTask)]
#[component(storage = "SparseSet")]
#[reflect(Component)]
pub struct RandomWaitTask{
    min: f32,
    max: f32,
    /// Seconds still to wait: drawn when the task starts (each time it does, so a loop waits
    /// a new random time every round). The task counts down itself instead of handing over to
    /// a WaitTask, so cancelling the job mid-wait (which removes the current task's component)
    /// leaves nothing behind to drive the entity's next job.
    left: Option<f32>
}
impl RandomWaitTask {
    pub fn new(min: f32, max: f32) -> Self {
        Self {min, max, left: None}
    }
}

#[derive(Component, Clone, Copy, Debug, Reflect, PGTask)]
#[component(storage = "SparseSet")]
#[reflect(Component)]
pub struct TeleportTask {
    pub loc: Vec3
}

#[derive(Component, Clone, Copy, Debug, Reflect, PGTask)]
#[component(storage = "SparseSet")]
#[reflect(Component)]
pub struct LoopTask {
    pub start_id:  u32, // Loops the tasks specified in the vector
    pub maxk:      Option<u32>
}
impl Default for LoopTask {
    fn default() -> Self {
        LoopTask{start_id: 0, maxk: None}
    }
}

pub fn despawn_task(
    mut commands:       Commands,
    tasks:              Query<Entity, (With<DespawnTask>, Without<JobPaused>)>
){
    for entity in tasks.iter(){
        commands.entity(entity).despawn();
    }
}

pub fn loop_task(
    mut commands:   Commands,
    mut tasks:      Query<(Entity, &LoopTask, &mut Job), Without<JobPaused>>
){
    for (task_entity, loop_task, mut job) in tasks.iter_mut(){
        if let Some(maxk) = loop_task.maxk {
            if job.loopk() >= maxk {
                job.loop_reset();
                job.next_task(&mut commands, &task_entity); 
            } else {
                job.loop_incr();
                job.jump_task(&mut commands, &task_entity, loop_task.start_id); 
            }
        }
    }
}

pub fn show_task(
    mut commands:   Commands,
    mut tasks:      Query<(Entity, &mut Visibility, &mut Job), (With<ShowTask>, Without<JobPaused>)>
){
    for (task_entity, mut vis, mut job) in tasks.iter_mut(){
        *vis = Visibility::Inherited;
        job.next_task(&mut commands, &task_entity);
    }
}

pub fn hide_task(
    mut commands:   Commands,
    mut tasks:      Query<(Entity, &mut Visibility, &mut Job), (With<HideTask>, Without<JobPaused>)>
){
    for (task_entity, mut vis, mut job) in tasks.iter_mut(){
        *vis = Visibility::Hidden;
        job.next_task(&mut commands, &task_entity);
    }
}

pub fn teleport_task(
    mut commands:   Commands,
    mut tasks:      Query<(Entity, &mut Transform, &TeleportTask, &mut Job), Without<JobPaused>>
){
    for (task_entity, mut transform, teleport_task, mut job) in tasks.iter_mut(){
        transform.translation = teleport_task.loc;
        job.next_task(&mut commands, &task_entity);
    }  
}

pub fn random_wait_task(
    mut commands:      Commands,
    time:              Res<Time>,
    mut tasks:         Query<(Entity, &mut RandomWaitTask, &mut Job), Without<JobPaused>>,
){
    for (task_entity, mut wait, mut job) in tasks.iter_mut(){
        let (min, max) = (wait.min, wait.max.max(wait.min));
        let left = wait.left.get_or_insert_with(|| rand::rng().random_range(min..=max));
        if *left > 0.0 {
            *left -= time.delta_secs();
        } else {
            // Removes this task (the current one) and starts the next.
            job.next_task(&mut commands, &task_entity);
        }
    }
}

pub fn wait_task_time(
    mut commands:   Commands,
    time:           Res<Time>,
    mut tasks:      Query<(Entity, &mut WaitTask, &mut Job), Without<JobPaused>>,
){
    for (task_entity, mut wait_task, mut job) in tasks.iter_mut(){
        match &mut wait_task.schedule {
            JobSchedule::RealDelay(delay) => {
                if *delay > 0.0 {
                    *delay -= time.delta_secs();
                } else {
                    job.next_task(&mut commands, &task_entity);
                    commands.entity(task_entity).remove::<WaitTask>();
                }
            }
            _ => {}
        }
    }
}


pub fn wait_idle_calendar(
    mut commands: Commands,
    calendar:     Res<Calendar>,
    mut tasks:    Query<(Entity, &mut WaitTask, &mut Job), Without<JobPaused>>
){
    for (task_entity, mut wait_task, mut job) in tasks.iter_mut(){
        match &mut wait_task.schedule {
                JobSchedule::Cron(cron) => {
                    if cron.is_time(&calendar){
                        job.next_task(&mut commands, &task_entity);
                        commands.entity(task_entity).remove::<WaitTask>();
                    }
                 }
                 JobSchedule::Delay(delay) => {
                    if *delay > 0 {
                        *delay -= 1;
                    } else {
                        commands.entity(task_entity).remove::<WaitTask>();
                        job.next_task(&mut commands, &task_entity);
                    }
                }
                _=> {}   
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use crate::prelude::{JobData, JobOnFail, JobTasks};

    fn world_with_waiting_job() -> (World, Entity) {
        let mut world = World::new();
        world.insert_resource(Time::<()>::default());
        let mut tasks = JobTasks::new();
        tasks.first(Box::new(RandomWaitTask::new(0.5, 1.0)));
        tasks.next(Box::new(ShowTask));
        let data = JobData { name: "Test", on_fail: JobOnFail::Cancel, tasks };
        let entity = world.spawn(Visibility::Hidden).id();
        world.run_system_once(move |mut commands: Commands| data.assign(&mut commands, entity)).unwrap();
        (world, entity)
    }

    fn tick(world: &mut World, secs: f32) {
        world.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(secs));
        world.run_system_once(random_wait_task).unwrap();
    }

    #[test]
    fn random_wait_counts_down_then_moves_on() {
        let (mut world, entity) = world_with_waiting_job();
        tick(&mut world, 0.0); // draws the delay
        let left = world.get::<RandomWaitTask>(entity).unwrap().left.unwrap();
        assert!((0.5..=1.0).contains(&left), "{left}");
        tick(&mut world, 0.3);
        assert!(world.get::<RandomWaitTask>(entity).is_some(), "still waiting");
        tick(&mut world, 1.0); // past it
        tick(&mut world, 0.0); // done: next task
        assert!(world.get::<RandomWaitTask>(entity).is_none());
        assert!(world.get::<ShowTask>(entity).is_some());
        assert!(world.get::<WaitTask>(entity).is_none(), "no WaitTask hand-over");
    }

    fn job(on_fail: JobOnFail, tasks: Vec<Box<dyn PGTask>>) -> JobData {
        JobData { name: "Test", on_fail, tasks: JobTasks::from_vec(tasks) }
    }

    fn with_job(world: &mut World, entity: Entity, f: impl Fn(&mut Job, &mut Commands) + Send + Sync + 'static) {
        world.run_system_once(move |mut commands: Commands, mut jobs: Query<&mut Job>| {
            f(&mut jobs.get_mut(entity).unwrap(), &mut commands);
        }).unwrap();
    }

    #[test]
    fn a_new_job_clears_the_old_ones_task() {
        let (mut world, entity) = world_with_waiting_job();
        let other = job(JobOnFail::Cancel, vec![Box::new(HideTask)]);
        world.run_system_once(move |mut commands: Commands| other.assign(&mut commands, entity)).unwrap();
        assert!(world.get::<RandomWaitTask>(entity).is_none(), "the old job's wait is gone");
        assert!(world.get::<HideTask>(entity).is_some());
        assert_eq!(world.get::<Job>(entity).unwrap().name(), "Test");
        // The same task type as the old one's current task: still there afterwards.
        let again = job(JobOnFail::Cancel, vec![Box::new(HideTask)]);
        world.run_system_once(move |mut commands: Commands| again.assign(&mut commands, entity)).unwrap();
        assert!(world.get::<HideTask>(entity).is_some());
    }

    #[test]
    fn failing_into_another_task_drops_the_failed_one() {
        let mut world = World::new();
        let entity = world.spawn(Visibility::Hidden).id();
        let data = job(JobOnFail::RunTask(1), vec![Box::new(RandomWaitTask::new(1.0, 1.0)), Box::new(ShowTask)]);
        world.run_system_once(move |mut commands: Commands| data.assign(&mut commands, entity)).unwrap();
        with_job(&mut world, entity, move |job, commands| job.fail(commands, &entity));
        assert!(world.get::<RandomWaitTask>(entity).is_none());
        assert!(world.get::<ShowTask>(entity).is_some());
    }

    #[test]
    fn jumping_to_a_missing_task_ends_the_job() {
        let (mut world, entity) = world_with_waiting_job();
        with_job(&mut world, entity, move |job, commands| job.jump_task(commands, &entity, 42));
        assert!(world.get::<Job>(entity).is_none());
        assert!(world.get::<RandomWaitTask>(entity).is_none());
    }

    #[test]
    fn a_paused_wait_keeps_its_time() {
        let (mut world, entity) = world_with_waiting_job();
        tick(&mut world, 0.0);
        let left = world.get::<RandomWaitTask>(entity).unwrap().left.unwrap();
        with_job(&mut world, entity, move |job, commands| job.pause(commands, &entity));
        tick(&mut world, 5.0);
        tick(&mut world, 5.0);
        assert_eq!(world.get::<RandomWaitTask>(entity).unwrap().left, Some(left), "paused: no countdown");
        with_job(&mut world, entity, move |job, commands| job.unpause(commands, &entity));
        tick(&mut world, 5.0);
        tick(&mut world, 0.0);
        assert!(world.get::<ShowTask>(entity).is_some(), "unpaused: went on");
    }

    #[test]
    fn cancelling_mid_wait_leaves_nothing_behind() {
        let (mut world, entity) = world_with_waiting_job();
        tick(&mut world, 0.2);
        world.run_system_once(move |mut commands: Commands, mut jobs: Query<&mut Job>| {
            jobs.get_mut(entity).unwrap().cancel(&mut commands, &entity);
        }).unwrap();
        assert!(world.get::<Job>(entity).is_none());
        assert!(world.get::<RandomWaitTask>(entity).is_none());
        assert!(world.get::<WaitTask>(entity).is_none());
    }
}
