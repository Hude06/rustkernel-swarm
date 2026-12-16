#include <pthread.h>
#include <stdio.h>
#include <stdatomic.h>
static pthread_rwlock_t rw = PTHREAD_RWLOCK_INITIALIZER;
static atomic_int done=0; static long a=0,b=0;
static void *churn(void *x){ return 0; }
static void *ww(void *x){ for(int r=0;r<21;r++){ pthread_rwlock_wrlock(&rw); a=r;b=r; pthread_rwlock_unlock(&rw);} atomic_store(&done,1); return 0; }
static void *rd(void *x){ while(!atomic_load(&done)){ pthread_rwlock_rdlock(&rw); long t=a; if(t!=b){} pthread_rwlock_unlock(&rw);} return 0; }
int main(void){
  pthread_t t; for(int i=0;i<12;i++){ pthread_create(&t,NULL,churn,0); pthread_join(t,0); }
  pthread_rwlock_wrlock(&rw); a=999; pthread_rwlock_unlock(&rw);
  pthread_t w,r[4]; pthread_create(&w,NULL,ww,0); for(int i=0;i<4;i++)pthread_create(&r[i],NULL,rd,0);
  void *x; pthread_join(w,&x); for(int i=0;i<4;i++)pthread_join(r[i],&x);
  printf("MAIN-DONE\n"); return 0;
}
